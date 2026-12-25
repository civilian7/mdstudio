//! 전역 구독자를 설치하므로 이 파일에는 시험을 하나만 둔다.

#[test]
fn init이_로그_파일에_한_줄을_쓴다() {
    let dir = tempfile::tempdir().unwrap();
    let guard = lumi_diag::init(
        lumi_diag::Options::new("diag-test")
            .log_dir(dir.path())
            .stderr(false)
            .panic_hook(false),
    )
    .unwrap();
    tracing::info!("tracing 한 줄");
    log::info!("log 크레이트 한 줄");
    assert!(guard.crash_dir().is_dir());
    drop(guard); // 대기 중인 로그를 비운다

    let mut all = String::new();
    for e in std::fs::read_dir(dir.path()).unwrap().flatten() {
        if e.path().extension().is_some_and(|x| x == "log") {
            all += &std::fs::read_to_string(e.path()).unwrap();
        }
    }
    assert!(all.contains("tracing 한 줄"), "{all}");
    assert!(all.contains("log 크레이트 한 줄"), "log 연결 실패: {all}");
}
