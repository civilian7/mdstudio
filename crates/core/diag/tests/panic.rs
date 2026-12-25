//! 패닉 훅은 전역이므로 이 파일에는 시험을 하나만 둔다.
use std::sync::{Arc, Mutex};

#[test]
fn 스레드_패닉이_보고서_파일을_만든다() {
    let dir = tempfile::tempdir().unwrap();
    let seen = Arc::new(Mutex::new(None));
    let s2 = seen.clone();
    lumi_diag::install_panic_hook(
        dir.path().to_path_buf(),
        "diag-test",
        "1.2.3",
        Some(Arc::new(move |r| *s2.lock().unwrap() = Some(r.clone()))),
    );
    let r = std::thread::Builder::new()
        .name("일꾼".into())
        .spawn(|| panic!("터졌다"))
        .unwrap()
        .join();
    assert!(r.is_err());
    let _ = std::panic::take_hook(); // 훅 복원

    let rep = seen.lock().unwrap().clone().expect("콜백 호출");
    assert_eq!(rep.message, "터졌다");
    assert_eq!(rep.thread, "일꾼");
    let path = rep.path.expect("파일 경로");
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("diag-test 1.2.3"));
    assert!(text.contains("메시지: 터졌다"));
    assert!(text.contains("백트레이스"));
}
