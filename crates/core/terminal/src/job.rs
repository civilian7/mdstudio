//! Windows: 세션마다 Job 객체(`KILL_ON_JOB_CLOSE`). 앱이 비정상 종료해도 OS 가 자식 셸과 그 자손을 끝낸다
//! (docs/39 2절, 고아 프로세스 금지). 다른 OS 에서는 빈 구현이다(Unix 는 alacritty 가 닫을 때 SIGHUP).

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::GetExitCodeProcess;

    /// Ctrl+C 를 무시하는 표시를 지운다. 이 표시는 자식 프로세스가 물려받는다: `CREATE_NEW_PROCESS_GROUP`으로 띄운 부모
    /// (일부 실행기·작업 스케줄러·시험 하네스)를 거친 앱이면 셸이 Ctrl+C(0x03)를 받아도 실행 중인 명령을 끊지 못한다.
    /// 콘솔이 없는 GUI 프로세스에는 해가 없다. 셸을 띄우기 전에 부른다.
    pub fn allow_ctrl_c() {
        // SAFETY: 처리기 없음(None)과 FALSE 는 "Ctrl+C 무시 표시를 끈다"는 뜻이다. 다른 상태를 건드리지 않는다.
        unsafe { SetConsoleCtrlHandler(None, 0) };
    }

    /// 닫으면(또는 프로세스가 죽으면) 안의 프로세스를 모두 끝내는 Job.
    pub struct Job(OwnedHandle);

    impl Job {
        pub fn new() -> Option<Self> {
            // SAFETY: 기본 보안 속성·이름 없음. 성공하면 우리가 소유한 핸들이다.
            let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if raw.is_null() {
                return None;
            }
            // SAFETY: 방금 만든, 아직 어디에도 넘기지 않은 핸들이다.
            let owned = unsafe { OwnedHandle::from_raw_handle(raw as _) };
            // SAFETY: 0 으로 채운 구조체에 플래그 하나만 켠다. 크기·클래스가 맞다.
            let ok = unsafe {
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    owned.as_raw_handle() as _,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const c_void,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            (ok != 0).then_some(Self(owned))
        }

        /// 프로세스를 Job 에 넣는다.
        pub fn assign(&self, process: *mut c_void) -> bool {
            // SAFETY: 두 핸들 모두 이 호출 동안 유효하다(호출자가 보장).
            unsafe { AssignProcessToJobObject(self.0.as_raw_handle() as _, process as _) != 0 }
        }

        /// Job 안 모든 프로세스를 끝낸다.
        pub fn kill(&self) {
            // SAFETY: 유효한 Job 핸들.
            unsafe { TerminateJobObject(self.0.as_raw_handle() as _, 1) };
        }
    }

    /// 프로세스 핸들 복사본(원본이 닫혀도 종료 코드를 읽는다).
    pub struct ProcessHandle(OwnedHandle);

    impl ProcessHandle {
        pub fn duplicate(raw: *mut c_void) -> Option<Self> {
            // SAFETY: 호출자가 이 호출 동안 유효한 핸들을 넘긴다.
            let borrowed = unsafe { BorrowedHandle::borrow_raw(raw as _) };
            borrowed.try_clone_to_owned().ok().map(Self)
        }

        /// 끝났으면 종료 코드(살아 있으면 `None`).
        pub fn exit_code(&self) -> Option<i32> {
            let mut code = 0u32;
            // SAFETY: 유효한 핸들과 쓸 수 있는 u32 자리.
            let ok = unsafe { GetExitCodeProcess(self.0.as_raw_handle() as _, &mut code) };
            (ok != 0 && code != 259 /* STILL_ACTIVE */).then_some(code as i32)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn allow_ctrl_c() {}

    pub struct Job;
    impl Job {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn assign(&self, _process: *mut std::ffi::c_void) -> bool {
            false
        }
        pub fn kill(&self) {}
    }
    pub struct ProcessHandle;
    impl ProcessHandle {
        pub fn duplicate(_raw: *mut std::ffi::c_void) -> Option<Self> {
            None
        }
        pub fn exit_code(&self) -> Option<i32> {
            None
        }
    }
}

pub use imp::{Job, ProcessHandle, allow_ctrl_c};
