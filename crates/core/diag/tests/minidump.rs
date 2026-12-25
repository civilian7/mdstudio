//! 미니덤프 끝까지 시험(격리된 자식 프로세스만 죽인다): 이 시험 실행 파일이
//! 1. 운전자: 자기 자신을 `LUMI_DIAG_CRASH_CHILD=<폴더>`로 띄우고 끝나기를 기다린 뒤 폴더에 덤프(`MDMP` 머리)와 가린 요약이 있는지 본다.
//! 2. 자식: 감시 프로세스(자기 자신, 감시 인자)를 띄워 처리기를 걸고 일부러 접근 위반을 낸다.
//! 3. 감시: `run_monitor_if_requested`.
//!
//! 다른 프로세스는 건드리지 않는다(자식·감시 프로세스는 이 시험이 띄운 것뿐이다). `harness = false`.

use std::time::{Duration, Instant};

const CHILD_ENV: &str = "LUMI_DIAG_CRASH_CHILD";

fn main() {
    if let Some(code) = lumi_diag::minidump::run_monitor_if_requested() {
        std::process::exit(code);
    }
    if let Ok(dir) = std::env::var(CHILD_ENV) {
        crash_child(dir.into());
    }
    // 시험 필터 인자(`cargo test -- 이름`)가 이 시험을 고르지 않으면 건너뛴다
    let filter: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    if !filter.is_empty() && !filter.iter().any(|f| "minidump_written_for_crashing_child".contains(f.as_str())) {
        return;
    }
    if std::env::args().any(|a| a == "--list") {
        println!("minidump_written_for_crashing_child: test");
        return;
    }
    minidump_written_for_crashing_child();
    println!("test minidump_written_for_crashing_child ... ok");
}

fn crash_child(dir: std::path::PathBuf) -> ! {
    let opts = lumi_diag::minidump::MonitorOptions {
        exe: std::env::current_exe().unwrap(),
        dump_dir: dir,
        keep: 5,
        app_name: "lumi-diag-test".into(),
        app_version: "0.0.0".into(),
    };
    let monitor = lumi_diag::minidump::start(&opts).expect("감시 시작");
    // 일부러 접근 위반(널 포인터 쓰기)
    #[allow(unsafe_code)]
    unsafe {
        std::ptr::null_mut::<u32>().write_volatile(0xDEAD);
    }
    drop(monitor);
    std::process::exit(0)
}

fn minidump_written_for_crashing_child() {
    let dir = tempfile::tempdir().unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .env(CHILD_ENV, dir.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!status.success(), "자식은 비정상 종료해야 한다: {status:?}");
    // 감시 프로세스가 덤프를 마칠 때까지 잠깐 기다린다
    let deadline = Instant::now() + Duration::from_secs(20);
    let dumps = loop {
        let f = lumi_diag::crash_files::list(dir.path());
        if let Some(d) = f.dumps.first()
            && lumi_diag::crash_files::dump_note(d).exists()
        {
            break f.dumps;
        }
        assert!(Instant::now() < deadline, "덤프가 생기지 않았다: {:?}", std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.path()).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(dumps.len(), 1);
    let bytes = std::fs::read(&dumps[0]).unwrap();
    assert!(bytes.len() > 1024 && bytes.starts_with(b"MDMP"), "미니덤프 머리: {} 바이트", bytes.len());
    let note = std::fs::read_to_string(lumi_diag::crash_files::dump_note(&dumps[0])).unwrap();
    assert!(note.contains("lumi-diag-test 0.0.0") && note.contains("보내지 않음"), "{note}");
    // 다음 시작 알림 대상
    assert_eq!(lumi_diag::crash_files::unnoticed(dir.path()).dumps.len(), 1);
}
