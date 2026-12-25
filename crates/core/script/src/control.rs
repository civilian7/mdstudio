//! 실행 한도와 실행 제어(취소·기한). docs/27 5.3·7.6.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 실행 한도. "제한 없음"은 만들 수 없다(docs/26 6.1): 0 이나 너무 큰 값은 [`Limits::clamped`]가 고친다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// 벽시계 전체(DB 대기 포함). 기본 1시간, 최대 24시간.
    pub wall: Duration,
    /// JS 실행 시간(호스트 대기를 뺀 바이트코드 시간). 무한 루프를 잡는다. 기본 60초.
    pub cpu: Duration,
    /// JS 힙. 기본 256MB.
    pub memory: usize,
    /// JS 스택 한도. 기본 1MB(전용 스레드 스택은 8MB). 엔진 기본값에 맡기면 스택 넘침으로 프로세스가 죽는다(docs/26 5.5).
    pub stack: usize,
}

/// 전용 스크립트 스레드 스택(엔진 스택 한도보다 넉넉히).
pub const THREAD_STACK: usize = 8 * 1024 * 1024;

impl Default for Limits {
    fn default() -> Self {
        Self {
            wall: Duration::from_secs(3600),
            cpu: Duration::from_secs(60),
            memory: 256 * 1024 * 1024,
            stack: 1024 * 1024,
        }
    }
}

impl Limits {
    pub const MAX_WALL: Duration = Duration::from_secs(24 * 3600);

    /// 0·과대 값을 고친 한도.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        let pick = |v: Duration, def: Duration, max: Duration| if v.is_zero() { def } else { v.min(max) };
        Self {
            wall: pick(self.wall, d.wall, Self::MAX_WALL),
            cpu: pick(self.cpu, d.cpu, Self::MAX_WALL),
            memory: if self.memory == 0 { d.memory } else { self.memory.clamp(8 * 1024 * 1024, 4096 * 1024 * 1024) },
            stack: if self.stack == 0 { d.stack } else { self.stack.clamp(64 * 1024, THREAD_STACK / 2) },
        }
    }
}

/// 실행이 멈춘 까닭(인터럽트·호스트 대기가 정한다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    Cancelled,
    /// 벽시계 한도.
    WallTimeout,
    /// JS 실행 시간 한도.
    CpuTimeout,
    /// 스크립트가 `exit(code)`로 끝냈다(0 이면 성공으로 끝난다). CLI 종료 코드가 된다.
    Exit(i32),
}

struct Inner {
    cancelled: AtomicBool,
    started: Mutex<Option<Instant>>,
    host_wait_ns: AtomicU64,
    limits: Mutex<Limits>,
    reason: Mutex<Option<StopReason>>,
}

/// 실행 하나의 제어 손잡이. 복제해 UI(중지 단추)와 스크립트 스레드가 함께 쓴다.
#[derive(Clone)]
pub struct RunControl(Arc<Inner>);

impl Default for RunControl {
    fn default() -> Self {
        Self::new(Limits::default())
    }
}

impl std::fmt::Debug for RunControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunControl").field("cancelled", &self.is_cancelled()).finish()
    }
}

impl RunControl {
    pub fn new(limits: Limits) -> Self {
        Self(Arc::new(Inner {
            cancelled: AtomicBool::new(false),
            started: Mutex::new(None),
            host_wait_ns: AtomicU64::new(0),
            limits: Mutex::new(limits.clamped()),
            reason: Mutex::new(None),
        }))
    }

    pub fn limits(&self) -> Limits {
        *self.0.limits.lock().unwrap()
    }

    /// 시작 시각을 지금으로(워커가 실행을 시작할 때).
    pub(crate) fn start(&self) {
        *self.0.started.lock().unwrap() = Some(Instant::now());
    }

    /// 중지(UI 중지 단추). 대기 중인 호스트 호출과 다음 바이트코드가 멈춘다. JS `try/catch`로 삼킬 수 없다.
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        self.set_reason(StopReason::Cancelled);
    }

    /// `exit(code)`: 실행을 끝낸다(취소와 같은 길로 멈추지만 까닭이 `Exit`). 이미 멈춘 까닭이 있으면 그대로 둔다.
    pub fn exit(&self, code: i32) {
        self.set_reason(StopReason::Exit(code));
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// 멈춘 까닭(멈추지 않았으면 `None`).
    pub fn stop_reason(&self) -> Option<StopReason> {
        *self.0.reason.lock().unwrap()
    }

    fn set_reason(&self, r: StopReason) {
        let mut g = self.0.reason.lock().unwrap();
        if g.is_none() {
            *g = Some(r);
        }
        self.0.cancelled.store(true, Ordering::SeqCst);
    }

    /// 시작부터 지금까지.
    pub fn elapsed(&self) -> Duration {
        self.0.started.lock().unwrap().map_or(Duration::ZERO, |s| s.elapsed())
    }

    /// JS 실행 시간 = 전체 − 호스트 대기.
    pub fn cpu_elapsed(&self) -> Duration {
        self.elapsed().saturating_sub(Duration::from_nanos(self.0.host_wait_ns.load(Ordering::Relaxed)))
    }

    /// 인터럽트 처리기·호스트 대기가 부른다: 멈춰야 하면 까닭을 기록하고 `Some`.
    pub fn should_stop(&self) -> Option<StopReason> {
        if let Some(r) = self.stop_reason() {
            return Some(r);
        }
        if self.is_cancelled() {
            self.set_reason(StopReason::Cancelled);
            return Some(StopReason::Cancelled);
        }
        let limits = self.limits();
        if self.elapsed() > limits.wall {
            self.set_reason(StopReason::WallTimeout);
            return Some(StopReason::WallTimeout);
        }
        if self.cpu_elapsed() > limits.cpu {
            self.set_reason(StopReason::CpuTimeout);
            return Some(StopReason::CpuTimeout);
        }
        None
    }

    /// 호스트 쪽 블로킹 대기(모든 DB 대기가 거치는 한 곳, docs/27 5.3). `poll(최대 대기)`가 결과를 내면 돌려주고,
    /// 취소·벽시계 한도·`deadline`(문장 시간)을 넘으면 `on_stop`(요청 취소)을 부르고 `Err`. 기다린 시간은 JS 실행 시간에서 뺀다.
    pub fn wait<T>(
        &self,
        deadline: Option<Instant>,
        mut poll: impl FnMut(Duration) -> Option<T>,
        on_stop: impl FnOnce(),
    ) -> Result<T, WaitError> {
        let began = Instant::now();
        let out = loop {
            if let Some(r) = self.stop_reason().or_else(|| self.is_cancelled().then_some(StopReason::Cancelled)) {
                break Err(WaitError::Stopped(r));
            }
            let wall = self.limits().wall;
            if self.elapsed() > wall {
                self.set_reason(StopReason::WallTimeout);
                break Err(WaitError::Stopped(StopReason::WallTimeout));
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                break Err(WaitError::Deadline);
            }
            if let Some(v) = poll(Duration::from_millis(50)) {
                break Ok(v);
            }
        };
        self.0.host_wait_ns.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
        if out.is_err() {
            on_stop();
        }
        out
    }

    /// 취소할 수 있는 잠(`sleep(ms)`).
    pub fn sleep(&self, d: Duration) -> Result<(), WaitError> {
        let until = Instant::now() + d;
        self.wait(
            None,
            |max| {
                let now = Instant::now();
                if now >= until {
                    return Some(());
                }
                std::thread::sleep(max.min(until - now));
                (Instant::now() >= until).then_some(())
            },
            || {},
        )
    }
}

/// 호스트 대기가 끝나지 못한 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitError {
    Stopped(StopReason),
    /// 호출자가 준 기한(문장 시간 제한).
    Deadline,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_cannot_be_unlimited() {
        let l = Limits { wall: Duration::ZERO, cpu: Duration::from_secs(10 * 24 * 3600), memory: 0, stack: 1 }.clamped();
        assert_eq!(l.wall, Duration::from_secs(3600));
        assert_eq!(l.cpu, Limits::MAX_WALL);
        assert_eq!(l.memory, 256 * 1024 * 1024);
        assert_eq!(l.stack, 64 * 1024);
    }

    #[test]
    fn wait_stops_on_cancel_and_deadline_and_excludes_host_time() {
        let c = RunControl::new(Limits { cpu: Duration::from_millis(50), ..Limits::default() });
        c.start();
        // 호스트 대기 120ms 는 JS 실행 시간에 들지 않는다
        let mut n = 0;
        let r = c.wait(None, |max| {
            n += 1;
            std::thread::sleep(max.min(Duration::from_millis(40)));
            (n == 3).then_some(7)
        }, || {});
        assert_eq!(r, Ok(7));
        assert!(c.cpu_elapsed() < Duration::from_millis(50), "{:?}", c.cpu_elapsed());
        assert_eq!(c.should_stop(), None);

        let mut stopped = false;
        let r: Result<(), _> = c.wait(Some(Instant::now()), |_| None, || stopped = true);
        assert_eq!(r, Err(WaitError::Deadline));
        assert!(stopped);

        let c2 = c.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            c2.cancel();
        });
        let r: Result<(), _> = c.wait(None, |max| {
            std::thread::sleep(max);
            None
        }, || {});
        assert_eq!(r, Err(WaitError::Stopped(StopReason::Cancelled)));
        assert_eq!(c.should_stop(), Some(StopReason::Cancelled));
    }
}
