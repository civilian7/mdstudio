//! **시험용 가짜 Everything**(Windows): 다른 이름 클래스로 알림 창을 띄워 WM_USER 값 묻기·WM_COPYDATA 질의 2 에 답한다.
//! 실제 Everything 이 없는 PC·CI 에서 주고받기 길을 끝까지 시험하려고 둔다(이 크레이트와 `lumi-filesearch` 시험이 쓴다).
//! 제품 코드는 부르지 않는다. 우리 코드(MIT OR Apache-2.0)이며, 응답은 MPL 파일의 `ipc::encode_list2`로 만든다.
//!
//! 응답은 Everything 처럼 **질의를 받은 뒤 따로**(창에 올린 메시지로) 보내고, 먼저 번호가 틀린 응답을 하나 보내 받는 쪽이 버리는지 본다.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassExW, SendMessageW,
    TranslateMessage, WM_APP, WM_COPYDATA, WNDCLASSEXW,
};

use crate::ipc::{self, Query2, RawItem, RawList};

/// 질의 → 전체 결과(쪽 나누기는 가짜가 `offset`·`max_results`로 자른다).
pub type Responder = Arc<dyn Fn(&Query2, &str) -> Vec<RawItem> + Send + Sync>;

/// 가짜가 질의에 어떻게 하는가.
#[derive(Clone)]
pub enum Behavior {
    /// 답한다.
    Reply(Responder),
    /// WM_COPYDATA 에 0 을 돌려준다(받지 않음).
    Reject,
    /// 받기만 하고 답하지 않는다.
    Silent,
    /// 망가진 바이트를 답한다.
    Garbage,
}

/// 가짜 설정.
#[derive(Clone)]
pub struct Config {
    pub behavior: Behavior,
    /// `EVERYTHING_IPC_IS_DB_LOADED` 답.
    pub db_loaded: bool,
    /// 색인에 있는 드라이브(0 = A:).
    pub indexed_drives: Vec<usize>,
}

impl Config {
    pub fn reply(f: impl Fn(&Query2, &str) -> Vec<RawItem> + Send + Sync + 'static) -> Self {
        Self { behavior: Behavior::Reply(Arc::new(f)), db_loaded: true, indexed_drives: (0..26).collect() }
    }
}

struct State {
    config: Config,
    pending: Vec<(Query2, String)>,
    seen: Arc<Mutex<Vec<(Query2, String)>>>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn send_copydata(to: HWND, from: HWND, id: usize, bytes: &mut [u8]) {
    let cds = COPYDATASTRUCT { dwData: id, cbData: bytes.len() as u32, lpData: bytes.as_mut_ptr().cast() };
    // SAFETY: cds·bytes 는 호출 동안 산다. 받는 창이 없으면 0 이 돌아올 뿐.
    unsafe { SendMessageW(to, WM_COPYDATA, from as WPARAM, &cds as *const COPYDATASTRUCT as LPARAM) };
}

unsafe extern "system" fn server_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == ipc::EVERYTHING_WM_IPC {
        return STATE.with(|s| {
            let s = s.borrow();
            let Some(s) = s.as_ref() else { return 0 };
            match wparam {
                ipc::EVERYTHING_IPC_GET_MAJOR_VERSION => 1,
                ipc::EVERYTHING_IPC_GET_MINOR_VERSION => 4,
                ipc::EVERYTHING_IPC_GET_REVISION => 1,
                ipc::EVERYTHING_IPC_GET_BUILD_NUMBER => 1032,
                ipc::EVERYTHING_IPC_IS_DB_LOADED => s.config.db_loaded as isize,
                ipc::EVERYTHING_IPC_IS_NTFS_DRIVE_INDEXED => s.config.indexed_drives.contains(&(lparam as usize)) as isize,
                _ => 0,
            }
        });
    }
    if msg == WM_COPYDATA && lparam != 0 {
        // SAFETY: WM_COPYDATA 의 lParam 은 처리기 동안 유효한 COPYDATASTRUCT.
        let cds = unsafe { &*(lparam as *const COPYDATASTRUCT) };
        if cds.dwData != ipc::EVERYTHING_IPC_COPYDATA_QUERY2W || cds.lpData.is_null() {
            return 0;
        }
        // SAFETY: lpData 는 cbData 바이트.
        let bytes = unsafe { std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize) };
        let Ok((q, text)) = ipc::decode_query2(bytes) else { return 0 };
        let post = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut()?;
            s.seen.lock().unwrap().push((q, text.clone()));
            match s.config.behavior {
                Behavior::Reject => Some(false),
                Behavior::Silent => Some(true),
                _ => {
                    s.pending.push((q, text));
                    Some(true)
                }
            }
        });
        if post == Some(true) {
            // SAFETY: 이 스레드의 창
            unsafe { PostMessageW(hwnd, WM_APP, 0, 0) };
        }
        return post.unwrap_or(false) as LRESULT;
    }
    if msg == WM_APP {
        let (jobs, behavior) = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.as_mut().unwrap();
            (std::mem::take(&mut s.pending), s.config.behavior.clone())
        });
        for (q, text) in jobs {
            let to = q.reply_hwnd as usize as HWND;
            let id = q.reply_copydata_message as usize;
            let all = match &behavior {
                Behavior::Garbage => {
                    send_copydata(to, hwnd, id, &mut [1, 2, 3]);
                    continue;
                }
                Behavior::Reply(f) => f(&q, &text),
                _ => continue,
            };
            let mut stale = ipc::encode_list2(&RawList { total: 99, request_flags: q.request_flags, ..RawList::default() });
            send_copydata(to, hwnd, id.wrapping_add(1), &mut stale);
            let total = all.len() as u32;
            let take = if q.max_results == ipc::EVERYTHING_IPC_ALLRESULTS { usize::MAX } else { q.max_results as usize };
            let items: Vec<RawItem> = all.into_iter().skip(q.offset as usize).take(take).collect();
            let mut reply = ipc::encode_list2(&RawList { total, offset: q.offset, request_flags: q.request_flags, sort_type: q.sort_type, items });
            send_copydata(to, hwnd, id, &mut reply);
        }
        return 0;
    }
    // SAFETY: 기본 처리기
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 돌고 있는 가짜. 떨어지면 창을 닫고 스레드를 끝낸다.
pub struct FakeEverything {
    class: String,
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<(Query2, String)>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl FakeEverything {
    pub fn start(config: Config) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let class = format!("LumiFakeEverything_{}_{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst));
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (ready_tx, ready_rx) = mpsc::channel();
        let (c, s, sn) = (class.clone(), stop.clone(), seen.clone());
        let thread = std::thread::spawn(move || {
            STATE.with(|st| *st.borrow_mut() = Some(State { config, pending: Vec::new(), seen: sn }));
            let name = wide(&c);
            // SAFETY: 0 으로 채운 뒤 필요한 칸만 채운다.
            let mut wc: WNDCLASSEXW = unsafe { std::mem::zeroed() };
            wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
            wc.lpfnWndProc = Some(server_proc);
            // SAFETY: 이 실행 파일 모듈
            wc.hInstance = unsafe { GetModuleHandleW(std::ptr::null()) };
            wc.lpszClassName = name.as_ptr();
            // SAFETY: wc·name 은 호출 동안 산다
            let ok = unsafe { RegisterClassExW(&wc) } != 0;
            let empty = wide("");
            // SAFETY: 등록한 클래스의 보이지 않는 창
            let hwnd = if ok {
                unsafe { CreateWindowExW(0, name.as_ptr(), empty.as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), wc.hInstance, std::ptr::null()) }
            } else {
                std::ptr::null_mut()
            };
            let _ = ready_tx.send(!hwnd.is_null());
            if hwnd.is_null() {
                return;
            }
            while !s.load(Ordering::SeqCst) {
                // SAFETY: 0 으로 채운 MSG, 이 스레드 메시지 꺼내기
                let mut msg: MSG = unsafe { std::mem::zeroed() };
                while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            // SAFETY: 이 스레드가 만든 창
            unsafe { DestroyWindow(hwnd) };
        });
        assert!(ready_rx.recv().unwrap_or(false), "가짜 Everything 창을 만들지 못함");
        Self { class, stop, seen, thread: Some(thread) }
    }

    /// 이 가짜에 닿는 클라이언트(앞에 없는 클래스 이름을 하나 둬서 대체 이름 찾기도 시험한다).
    pub fn client(&self) -> crate::Client {
        crate::Client::with_window_classes(vec!["LumiNoSuchEverythingClass".into(), self.class.clone()]).with_timeout(Duration::from_secs(5))
    }

    /// 지금까지 받은 질의(머리, 글).
    pub fn seen(&self) -> Vec<(Query2, String)> {
        self.seen.lock().unwrap().clone()
    }
}

impl Drop for FakeEverything {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
