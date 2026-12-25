//! DLL 검색 순서 강화(Windows, docs/93 낮음 「DLL 검색 순서 미강화」). `main` 맨 앞에서 한 번 부른다.
//!
//! 이름만으로 `LoadLibrary` 하는 코드(포크 GPU 드라이버 판 조회, 시스템 DLL 이 안에서 부르는 것 등)가 현재 폴더·PATH 의
//! 가짜 DLL 을 먹지 않게, 이 뒤의 동적 로딩은 **System32 에서만** 찾게 한다.
//! - 앱 폴더는 넣지 않는다: MDStudio 는 앱 폴더에 DLL 을 싣지 않는다(빌드 결과·패키지에 DLL 없음, `libloading`·
//!   `load_extension` 없음, SQLite 는 정적 — docs/94 12.13). 스토어 밖 zip 판을 「다운로드」에 푼 채 실행하면 앱 폴더가 곧
//!   공격자가 파일을 떨굴 수 있는 곳이 된다.
//! - 정적 가져오기(실행 파일 import 표)는 로더가 `main` 전에 풀기 때문에 여기서 막지 못한다 — 링커
//!   `/DEPENDENTLOADFLAG:0x800`(`build.rs`) 몫.
//! - 전체 경로로 부르는 것(COM 서버·셸 확장·IME·인쇄 드라이버)은 영향이 없다.
//! - **실패를 삼키지 않는다**(docs/93 재점검 10): 두 호출의 반환값을 본다. `main` 맨 앞은 로거를 만들기 전이라 실패(이름·오류 값)를
//!   적어 두었다가 로거가 생긴 뒤 [`log_failures`] 가 한 줄씩 남긴다 — 강화 없이 돌고 있다는 것을 로그로 알 수 있게.

use std::sync::atomic::{AtomicU32, Ordering};

/// 호출별 실패 값(`GetLastError`, 0 = 성공했거나 아직 부르지 않음). 차례는 [`CALLS`].
static FAILED: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
const CALLS: [&str; 2] = ["SetDefaultDllDirectories", "SetDllDirectoryW"];

#[cfg(windows)]
pub fn harden() {
    // kernel32 (Windows 8 이상, 7 은 KB2533623 — 지원 하한 10 1809)
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
        fn SetDllDirectoryW(path_name: *const u16) -> i32;
        fn GetLastError() -> u32;
    }
    // SAFETY: 인자는 상수와 NUL 로 끝나는 빈 문자열뿐이다. `GetLastError` 는 실패한 호출 바로 뒤에 읽는다.
    unsafe {
        // 이후 LoadLibrary(Ex)·지연 로딩의 기본 검색 = System32 만(현재 폴더·PATH·앱 폴더 빠짐)
        if SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) == 0 {
            FAILED[0].store(GetLastError().max(1), Ordering::Relaxed);
        }
        // 기본 검색을 쓰는 옛 경로에서도 현재 폴더를 뺀다("" = 현재 폴더 제거)
        if SetDllDirectoryW([0u16].as_ptr()) == 0 {
            FAILED[1].store(GetLastError().max(1), Ordering::Relaxed);
        }
    }
}

#[cfg(not(windows))]
pub fn harden() {}

/// 실패 값들 → 로그 줄(성공이면 빈 목록).
fn failure_lines(codes: [u32; 2]) -> Vec<String> {
    CALLS.iter().zip(codes).filter(|(_, code)| *code != 0).map(|(name, code)| format!("DLL 검색 강화 실패: {name} (오류 {code}) — 동적 로딩이 System32 로 좁혀지지 않았다")).collect()
}

/// [`harden`] 이 실패했으면 로그에 남긴다 — 로거를 만든 **뒤에** 한 번 부른다(그 전에는 남길 곳이 없다). 적은 뒤 값은 지운다.
pub fn log_failures() {
    for line in failure_lines([FAILED[0].swap(0, Ordering::Relaxed), FAILED[1].swap(0, Ordering::Relaxed)]) {
        log::warn!("{line}");
    }
}

#[cfg(test)]
mod tests {
    /// 성공(0)은 아무 줄도 없고, 실패는 호출 이름과 오류 값을 한 줄씩 낸다.
    #[test]
    fn failures_become_log_lines() {
        assert!(super::failure_lines([0, 0]).is_empty());
        let one = super::failure_lines([87, 0]);
        assert!(one.len() == 1 && one[0].contains("SetDefaultDllDirectories") && one[0].contains("87"), "{one:?}");
        let both = super::failure_lines([5, 6]);
        assert!(both.len() == 2 && both[1].contains("SetDllDirectoryW") && both[1].contains('6'), "{both:?}");
    }
}
