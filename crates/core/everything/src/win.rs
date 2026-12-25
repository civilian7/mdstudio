// SPDX-License-Identifier: MPL-2.0
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Original work: EverythingImpl.pas (`_Everything_Query_Thread_Proc`, `_Everything_Window_Proc`,
//   `_Everything_SendIPCQuery2`, `_Everything_ChangeWindowMessageFilter`, `Everything_GetMajorVersion` …)
//   of delphilite/EverythingSDK — https://github.com/delphilite/EverythingSDK
//   commit 69171649 (2024-09-04)
//   Copyright (c) 1998-2024 Super Studio, Author: Lsuper. Licensed under MPL-2.0.
// This file: Rust port (2026, lumiStudio / SQLStudio project). Covered Software under MPL-2.0.
//
// ★ 파일 단위 카피레프트(MPL-2.0): 이 파일을 고쳐 배포하면 **이 파일**의 소스를 MPL-2.0 으로 구할 수 있게 해야 한다.
//   다른 파일에는 번지지 않는다(docs/44-everything-ipc.md).
//
//! Windows 쪽 주고받기: 숨은 응답 창 + WM_COPYDATA. **이 크레이트의 unsafe 는 모두 이 파일에 있다.**
//!
//! 원본과 다른 점(이식하며 고친 것):
//! - 원본은 응답을 전역 변수에 두고 잠금으로 막는다 → 여기서는 **스레드 칸**(`SLOT`)에 둔다. 응답 창의 창 프로시저는 창을 만든
//!   스레드에서만 불리므로 스레드마다 질의 하나가 정확히 맞물린다(여러 스레드가 동시에 물어도 섞이지 않는다).
//! - 원본은 `WaitMessage` + 무한 대기다 → **기한·취소**를 25 ms 마다 본다. `SendMessage` 대신 `SendMessageTimeoutW`
//!   (`SMTO_ABORTIFHUNG`)라 Everything 이 멈춰 있어도 이쪽이 묶이지 않는다.
//! - 원본은 `PeekMessage(0, …)`로 그 스레드의 모든 창 메시지를 처리한다 → 여기서는 **응답 창 것만** 꺼낸다(보낸 메시지는
//!   어차피 처리된다). 그래서 다른 창을 가진 스레드에서 불러도 남의 메시지를 건드리지 않는다(그래도 UI 스레드는 피할 것).
//! - 응답의 `dwData`가 이번 질의 번호와 같을 때만 받는다(늦게 온 옛 응답·남이 보낸 WM_COPYDATA 는 버린다).

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, MSG, MSGFLT_ALLOW,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_POSTMESSAGE, QS_SENDMESSAGE, RegisterClassExW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    TranslateMessage, WM_COPYDATA, WNDCLASSEXW,
};

use crate::ipc;

/// 응답 창 클래스(원본 `EVERYTHING_DLL`과 겹치지 않게 우리 이름).
const REPLY_CLASS: &str = "LumiEverythingReply";
const ERROR_TIMEOUT: u32 = 1460;

/// Everything 알림 창 손잡이(정수로 들고 다닌다 — 스레드를 넘길 수 있게).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target(isize);

pub(crate) enum WinError {
    /// 창을 만들지 못했다(OS 오류 번호).
    Window(u32),
    /// Everything 이 질의를 받지 않았다(`SendMessage`가 0 — 1.4.1 미만이거나 IPC 꺼짐).
    Rejected,
    /// 질의 보내기 중 창이 사라졌다.
    Gone,
    Timeout,
    Cancelled,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 클래스 이름들 중 처음 찾은 Everything 알림 창.
pub(crate) fn find(classes: &[String]) -> Option<Target> {
    classes.iter().find_map(|c| {
        let w = wide(c);
        // SAFETY: 끝이 NUL 인 UTF-16 글을 넘긴다. 창 이름은 null(아무것이나).
        let h = unsafe { FindWindowW(w.as_ptr(), std::ptr::null()) };
        (!h.is_null()).then_some(Target(h as isize))
    })
}

/// `EVERYTHING_WM_IPC`(= WM_USER)로 값 하나를 묻는다. 멈춘 창·시간 초과·사라진 창이면 `None`.
pub(crate) fn ask(target: Target, wparam: usize, lparam: isize, timeout: Duration) -> Option<usize> {
    let mut out: usize = 0;
    // SAFETY: 창 손잡이는 정수에서 되돌린 것이다(사라졌으면 호출이 0 을 돌려줄 뿐). 결과 칸은 지역 변수.
    let ok = unsafe {
        SendMessageTimeoutW(target.0 as HWND, ipc::EVERYTHING_WM_IPC, wparam, lparam, SMTO_ABORTIFHUNG, millis(timeout), &mut out)
    };
    (ok != 0).then_some(out)
}

fn millis(d: Duration) -> u32 {
    d.as_millis().clamp(1, u32::MAX as u128) as u32
}

/// 이 스레드가 기다리는 응답.
struct Slot {
    window: isize,
    want: usize,
    data: Option<Vec<u8>>,
}

thread_local! {
    static SLOT: RefCell<Option<Slot>> = const { RefCell::new(None) };
}

unsafe extern "system" fn reply_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA && lparam != 0 {
        // SAFETY: WM_COPYDATA 의 lParam 은 보낸 쪽이 만든 COPYDATASTRUCT 를 가리키고, 이 처리기가 끝날 때까지 유효하다(OS 가 복사해 준 것).
        let cds = unsafe { &*(lparam as *const COPYDATASTRUCT) };
        let handled = SLOT.with(|s| {
            // 창 프로시저 안에서 패닉하면 프로세스가 끝난다 — 빌림 실패는 조용히 무시
            let Ok(mut s) = s.try_borrow_mut() else { return false };
            let Some(slot) = s.as_mut() else { return false };
            if slot.window != hwnd as isize || slot.want != cds.dwData || slot.data.is_some() {
                return false;
            }
            let bytes = if cds.cbData == 0 || cds.lpData.is_null() {
                Vec::new()
            } else {
                // SAFETY: lpData 는 cbData 바이트를 가리킨다(위와 같은 수명). 곧바로 복사한다(원본의 CopyMemory).
                unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) }.to_vec()
            };
            slot.data = Some(bytes);
            true
        });
        if handled {
            return 1;
        }
    }
    // SAFETY: 처리하지 않은 메시지는 기본 처리기로.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn register_class() -> bool {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    *REGISTERED.get_or_init(|| {
        let name = wide(REPLY_CLASS);
        // SAFETY: 구조체는 0 으로 채운 뒤 필요한 칸만 채운다(모든 칸이 정수·포인터·Option<fn>이라 0 이 올바른 값).
        let mut wc: WNDCLASSEXW = unsafe { std::mem::zeroed() };
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(reply_proc);
        // SAFETY: null = 이 프로세스의 실행 파일 모듈.
        wc.hInstance = unsafe { GetModuleHandleW(std::ptr::null()) };
        wc.lpszClassName = name.as_ptr();
        // SAFETY: wc 와 이름 버퍼가 호출 동안 살아 있다. 클래스 이름은 OS 가 복사한다.
        let atom = unsafe { RegisterClassExW(&wc) };
        // 이미 있으면(ERROR_CLASS_ALREADY_EXISTS = 1410) 그대로 쓴다
        atom != 0 || unsafe { GetLastError() } == 1410
    })
}

/// 응답 창(떨어질 때 지운다, 스레드 칸도 비운다).
struct ReplyWindow(HWND);

impl Drop for ReplyWindow {
    fn drop(&mut self) {
        SLOT.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                *s = None;
            }
        });
        // SAFETY: 이 스레드가 만든 창이다.
        unsafe { DestroyWindow(self.0) };
    }
}

/// 질의 하나를 보내고 응답 바이트를 기다린다. `build(응답 창, 응답 번호)` = 보낼 `EVERYTHING_IPC_QUERY2` 바이트.
/// 이 스레드에서 응답 창을 만들고 메시지를 꺼내므로 **UI 스레드가 아닌 일꾼 스레드**에서 부를 것.
pub(crate) fn query(
    target: Target,
    reply_id: u32,
    build: impl FnOnce(u32) -> Vec<u8>,
    deadline: Instant,
    cancel: &dyn Fn() -> bool,
) -> Result<Vec<u8>, WinError> {
    if !register_class() {
        // SAFETY: 바로 앞 OS 호출의 오류 번호
        return Err(WinError::Window(unsafe { GetLastError() }));
    }
    let class = wide(REPLY_CLASS);
    let empty = wide("");
    // SAFETY: 등록한 클래스로 보이지 않는 창(스타일 0, 원본과 같음)을 만든다. 이름 버퍼는 호출 동안 산다.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            empty.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        // SAFETY: 바로 앞 OS 호출의 오류 번호
        return Err(WinError::Window(unsafe { GetLastError() }));
    }
    let window = ReplyWindow(hwnd);
    // Everything 이 관리자 권한이고 우리가 아니어도(UIPI) 응답 WM_COPYDATA 가 들어오게(원본 `_Everything_ChangeWindowMessageFilter`)
    // SAFETY: 우리 창, 구조체 인자는 null(선택).
    unsafe { ChangeWindowMessageFilterEx(window.0, WM_COPYDATA, MSGFLT_ALLOW, std::ptr::null_mut()) };
    SLOT.with(|s| *s.borrow_mut() = Some(Slot { window: hwnd as isize, want: reply_id as usize, data: None }));

    // 창 손잡이는 32비트면 충분하다(x64 에서도, 헤더 주석)
    let mut bytes = build(hwnd as usize as u32);
    let cds = COPYDATASTRUCT { dwData: ipc::EVERYTHING_IPC_COPYDATA_QUERY2W, cbData: bytes.len() as u32, lpData: bytes.as_mut_ptr().cast() };
    let mut accepted: usize = 0;
    let remaining = deadline.saturating_duration_since(Instant::now());
    // SAFETY: cds 와 bytes 는 호출이 끝날 때까지 산다(WM_COPYDATA 는 OS 가 받는 쪽으로 복사한다).
    let sent = unsafe {
        SendMessageTimeoutW(target.0 as HWND, WM_COPYDATA, hwnd as WPARAM, &cds as *const COPYDATASTRUCT as LPARAM, SMTO_ABORTIFHUNG, millis(remaining), &mut accepted)
    };
    if sent == 0 {
        // SAFETY: 바로 앞 OS 호출의 오류 번호
        return Err(if unsafe { GetLastError() } == ERROR_TIMEOUT { WinError::Timeout } else { WinError::Gone });
    }
    if accepted == 0 {
        return Err(WinError::Rejected);
    }
    loop {
        // SAFETY: MSG 는 0 으로 채운 정수·포인터 구조체. 응답 창 것만 꺼낸다(보낸 메시지는 Peek 이 먼저 처리한다).
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut msg, window.0, 0, 0, PM_REMOVE) } != 0 {
            // SAFETY: 방금 꺼낸 메시지
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if let Some(data) = SLOT.with(|s| s.borrow_mut().as_mut().and_then(|slot| slot.data.take())) {
            return Ok(data);
        }
        if cancel() {
            return Err(WinError::Cancelled);
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(WinError::Timeout);
        }
        let wait = (deadline - now).min(Duration::from_millis(25));
        // SAFETY: 기다릴 손잡이 없음, 보낸 메시지·올린 메시지가 오면 깬다.
        unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, millis(wait), QS_SENDMESSAGE | QS_POSTMESSAGE) };
    }
}
