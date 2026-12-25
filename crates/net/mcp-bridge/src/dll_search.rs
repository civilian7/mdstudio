//! DLL 검색 순서 강화(Windows, docs/93 재점검 10). `main` 맨 앞에서 한 번 부른다 — MDStudio `apps/md-studio/src/dll_search.rs` 와 같은 규칙.
//!
//! 이 다리는 AI 앱(Claude Desktop·Codex …)이 **그 앱의 작업 폴더에서** 띄운다. 이름만으로 `LoadLibrary` 하는 코드(시스템 DLL 이 안에서
//! 부르는 것, 키 저장소·소켓 공급자)가 현재 폴더·PATH 의 가짜 DLL 을 먹지 않게, 이 뒤의 동적 로딩은 **System32 에서만** 찾는다.
//! 다리는 토큰을 쥐는 프로세스다. 정적 가져오기(import 표)는 로더가 `main` 전에 풀므로 링크 옵션 `/DEPENDENTLOADFLAG:0x800`
//! (`build.rs`) 몫이다. 다리 옆에 싣는 DLL 은 없다.

/// 실패한 호출 이름과 `GetLastError` 값(성공이면 빈 목록). 표준 출력은 프로토콜 전용이라 부르는 쪽이 표준 오류로 적는다.
#[cfg(windows)]
fn harden_calls() -> Vec<(&'static str, u32)> {
    // kernel32 (Windows 8 이상 — 지원 하한 10 1809)
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
        fn SetDllDirectoryW(path_name: *const u16) -> i32;
        fn GetLastError() -> u32;
    }
    let mut failed = Vec::new();
    // SAFETY: 인자는 상수와 NUL 로 끝나는 빈 문자열뿐이다. `GetLastError` 는 실패한 호출 바로 뒤에 읽는다.
    unsafe {
        // 이후 LoadLibrary(Ex)·지연 로딩의 기본 검색 = System32 만(현재 폴더·PATH·앱 폴더 빠짐)
        if SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) == 0 {
            failed.push(("SetDefaultDllDirectories", GetLastError()));
        }
        // 기본 검색을 쓰는 옛 경로에서도 현재 폴더를 뺀다("" = 현재 폴더 제거)
        if SetDllDirectoryW([0u16].as_ptr()) == 0 {
            failed.push(("SetDllDirectoryW", GetLastError()));
        }
    }
    failed
}

/// 강화한다. 실패한 호출은 표준 오류에 한 줄씩 남긴다(다리는 계속 돈다 — 강화 없이 도는 것을 알 수 있게).
#[cfg(windows)]
pub fn harden() {
    for (name, code) in harden_calls() {
        eprintln!("{}: DLL 검색 강화 실패: {name} (오류 {code})", super::me());
    }
}

#[cfg(not(windows))]
pub fn harden() {}

#[cfg(all(test, windows))]
mod tests {
    /// 지원하는 Windows(10 1809 이상)에서는 두 호출 모두 성공한다 — 실패를 삼키지 않고 돌려주는지도 함께 본다(성공이면 빈 목록).
    /// 시험 프로세스의 DLL 검색도 System32 로 좁아지지만 이 시험 실행 파일은 앱 폴더 DLL 을 쓰지 않는다.
    #[test]
    fn hardening_calls_succeed_and_report_nothing() {
        assert_eq!(super::harden_calls(), Vec::<(&str, u32)>::new());
    }
}
