//! 기동 구간 측정(환경 변수 `MDSTUDIO_STARTUP_TRACE=1`일 때만): 프로세스 시작부터 각 단계까지 걸린 시간을
//! `%TEMP%\mdstudio-startup.log`(없으면 표준 오류)에 한 줄씩 적는다. 꺼져 있으면 비용이 없다.

use std::io::Write as _;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Instant;

struct Trace {
    start: Instant,
    last: Mutex<Instant>,
}

fn trace() -> Option<&'static Trace> {
    static T: OnceLock<Option<Trace>> = OnceLock::new();
    T.get_or_init(|| std::env::var_os("MDSTUDIO_STARTUP_TRACE").filter(|v| !v.is_empty()).map(|_| Trace { start: Instant::now(), last: Mutex::new(Instant::now()) })).as_ref()
}

/// 시작 표식(`main` 맨 앞에서 한 번 부른다).
/// 환경 변수로 앱을 **조작하는** 측정·화면 확인 길(편집기 자동 타자 `MDSTUDIO_TRACE_EDITOR`·미리보기 조작 `MDSTUDIO_TRACE_PREVIEW`·명령
/// 실행 `MDSTUDIO_TRACE_COMMANDS`)은 디버그 빌드와 `trace-drive` 기능 빌드(릴리스 측정용)에만 있다 — 배포 판에서는 환경 변수가 있어도
/// 아무것도 하지 않는다(docs/93 「시험용 환경 변수」). 시간 기록(`MDSTUDIO_STARTUP_TRACE`)·보기 형태(`MDSTUDIO_TRACE_VIEW`)는 읽기만
/// 하거나 보기만 바꾸므로 릴리스에도 남긴다(릴리스 화면 확인 절차, docs/83).
pub(crate) const fn drive_allowed() -> bool {
    cfg!(any(debug_assertions, feature = "trace-drive"))
}

pub(crate) fn begin() {
    mark("main start");
}

/// `label` 단계에 닿았다: 처음부터의 시간과 앞 표식과의 차이를 적는다.
pub(crate) fn mark(label: &str) {
    let Some(t) = trace() else { return };
    let now = Instant::now();
    let delta = {
        let mut last = t.last.lock().unwrap_or_else(|e| e.into_inner());
        let d = now.duration_since(*last);
        *last = now;
        d
    };
    let line = format!("+{:>7.1} ms  (Δ{:>7.1} ms)  {label}\n", now.duration_since(t.start).as_secs_f64() * 1000.0, delta.as_secs_f64() * 1000.0);
    let path = std::env::temp_dir().join("mdstudio-startup.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    } else {
        eprint!("{line}");
    }
}

/// UI 스레드가 얼마나 늦게 응답하는지 지켜본다: 100ms 마다 깨어나 기대보다 250ms 넘게 늦으면 적는다(추적이 켜졌을 때만).
pub(crate) fn watch_stalls(cx: &mut gpui_kit::App) {
    if trace().is_none() {
        return;
    }
    #[cfg(all(windows, feature = "trace-drive"))]
    stall_sampler::start();
    cx.spawn(async move |cx| {
        loop {
            let t = Instant::now();
            cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
            let late = t.elapsed().saturating_sub(std::time::Duration::from_millis(100));
            #[cfg(all(windows, feature = "trace-drive"))]
            stall_sampler::beat();
            if late > std::time::Duration::from_millis(250) {
                mark(&format!("UI thread stall {:.0} ms", late.as_secs_f64() * 1000.0));
            }
        }
    })
    .detach();
}

/// 이 표식을 한 번만(첫 그리기 같은 반복 지점).
pub(crate) fn mark_once(flag: &'static std::sync::atomic::AtomicBool, label: &str) {
    if trace().is_some() && !flag.swap(true, std::sync::atomic::Ordering::Relaxed) {
        mark(label);
    }
}

/// 걸음(8ms 타이머)마다 늦게 깬 시간(= UI 스레드가 막힌 시간)을 모은다. `done` 이 참이 된 걸음까지의 시간과, 그 뒤 `tail` 동안
/// (첫 그리기 몫)까지의 늦음 최대·합을 돌려준다.
struct Probe {
    ready: Option<std::time::Duration>,
    max: std::time::Duration,
    sum: std::time::Duration,
}

async fn probe(cx: &mut gpui_kit::AsyncWindowContext, limit: std::time::Duration, tail: std::time::Duration, mut done: impl FnMut(&mut gpui_kit::App) -> bool) -> Probe {
    let step = std::time::Duration::from_millis(8);
    let start = Instant::now();
    let mut p = Probe { ready: None, max: Default::default(), sum: Default::default() };
    loop {
        let t = Instant::now();
        cx.background_executor().timer(step).await;
        let late = t.elapsed().saturating_sub(step);
        p.max = p.max.max(late);
        p.sum += late;
        if p.ready.is_none() && cx.update(|_, cx| done(cx)).unwrap_or(true) {
            p.ready = Some(start.elapsed());
        }
        let end = p.ready.map_or(limit, |r| r + tail);
        if start.elapsed() >= end {
            return p;
        }
    }
}

fn report(label: &str, p: &Probe) {
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    mark(&format!(
        "probe {label}: ready {} · UI late max {:.0} ms · sum {:.0} ms",
        p.ready.map_or("timeout".to_string(), |r| format!("{:.0} ms", ms(r))),
        ms(p.max),
        ms(p.sum)
    ));
}

/// 측정용 미리보기 자동 조작(추적이 켜졌고 `MDSTUDIO_TRACE_PREVIEW=<시험 문서 폴더>` 일 때만 — 그 폴더 안 문서에만 글자를 친다, 편집기만 보기로 문서를 열어 둔 채 띄운다 —
/// `MDSTUDIO_TRACE_VIEW=editor`): 나란히·미리보기만으로 바꾸기, 미리보기만에서 끝·쪽 아래, 나란히에서 편집기를 먼 곳으로 굴리기,
/// 글자 입력, 탭 바꾸기(둘 이상 열었을 때)마다 준비까지의 시간과 UI 스레드 막힘을 적는다.
pub(crate) fn drive_preview(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    use crate::view_mode::{self, ViewMode};
    use gpui_kit::base::input::RopeExt as _;
    use gpui_kit::px;
    if !drive_allowed() || trace().is_none() || std::env::var_os("MDSTUDIO_TRACE_PREVIEW").is_none() {
        return;
    }
    fn tab(cx: &gpui_kit::App) -> Option<gpui_kit::Entity<crate::tab::MdTab>> {
        crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab())
    }
    fn ready(cx: &mut gpui_kit::App) -> bool {
        tab(cx).is_some_and(|t| t.read(cx).preview_entity().read(cx).trace_state(cx).0)
    }
    fn state(cx: &mut gpui_kit::App) -> String {
        tab(cx).map_or(String::new(), |t| format!("{:?}", t.read(cx).preview_entity().read(cx).trace_state(cx)))
    }
    let docs = std::path::PathBuf::from(std::env::var_os("MDSTUDIO_TRACE_PREVIEW").unwrap_or_default());
    if !docs.is_dir() {
        mark("drive preview: MDSTUDIO_TRACE_PREVIEW must be the test documents folder");
        return;
    }
    let limit = std::time::Duration::from_secs(30);
    let tail = std::time::Duration::from_millis(600);
    window
        .spawn(cx, async move |cx| {
            // 인수로 준 문서(가장 긴 글)가 다 읽힐 때까지 기다려 그 탭을 지금 탭으로
            for _ in 0..600 {
                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                let found = cx
                    .update(|window, cx| {
                        let Some(a) = crate::area::AreaHandle::get(cx) else { return false };
                        // 시험 문서 폴더(`MDSTUDIO_TRACE_PREVIEW` 값) 안 파일만 — 다른 문서에 글자를 치지 않게
                        let lens: Vec<usize> = a
                            .read(cx)
                            .tabs()
                            .iter()
                            .map(|t| {
                                let t = t.read(cx);
                                if t.path().is_some_and(|p| p.starts_with(&docs)) { t.editor().read(cx).text().len() } else { 0 }
                            })
                            .collect();
                        match lens.iter().enumerate().max_by_key(|(_, l)| **l) {
                            Some((ix, &l)) if l > 1000 => {
                                a.update(cx, |a, cx| a.select(ix, window, cx));
                                mark(&format!("drive preview: document {} KiB in tab {ix}", l / 1024));
                                true
                            }
                            _ => false,
                        }
                    })
                    .unwrap_or(false);
                if found {
                    break;
                }
            }
            let ok = cx
                .update(|_, cx| tab(cx).is_some_and(|t| t.read(cx).path().is_some_and(|p| p.starts_with(&docs))))
                .unwrap_or(false);
            if !ok {
                mark("drive preview: no test document open — stop");
                std::process::exit(3);
            }
            // 비교용: 편집기 줄 바꿈을 끈 채(`MDSTUDIO_TRACE_NOWRAP`) — 나란히로 바꿀 때 편집기 다시 감기 몫을 가른다
            if std::env::var_os("MDSTUDIO_TRACE_NOWRAP").is_some() {
                let _ = cx.update(|_, cx| lumi_shell::dispatch(cx, "view.word_wrap"));
                mark("drive preview: soft wrap toggled off");
            }
            cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
            for (label, mode) in [("split 1", ViewMode::Split), ("editor", ViewMode::Editor), ("preview 1", ViewMode::Preview), ("editor", ViewMode::Editor), ("split 2", ViewMode::Split), ("preview 2", ViewMode::Preview)] {
                let _ = cx.update(|_, cx| view_mode::set(mode, cx));
                if mode == ViewMode::Editor {
                    cx.background_executor().timer(std::time::Duration::from_millis(800)).await;
                    continue;
                }
                let p = probe(cx, limit, tail, ready).await;
                report(&format!("mode {label}"), &p);
                let s = cx.update(|_, cx| state(cx)).unwrap_or_default();
                mark(&format!("  state {s}"));
            }
            // 미리보기만: 끝으로·쪽 아래·처음으로
            for (label, k) in [("preview End", 1u8), ("preview Home", 2), ("preview PageDown", 0)] {
                let _ = cx.update(|_, cx| {
                    if let Some(t) = tab(cx) {
                        let p = t.read(cx).preview_entity().clone();
                        p.update(cx, |p, cx| p.trace_key(k, cx));
                    }
                });
                let p = probe(cx, std::time::Duration::from_millis(1500), tail, |_| false).await;
                report(label, &p);
                let s = cx.update(|_, cx| state(cx)).unwrap_or_default();
                mark(&format!("  state {s}"));
            }
            // 나란히: 편집기를 먼 곳으로(구간 이동)
            let _ = cx.update(|_, cx| view_mode::set(ViewMode::Split, cx));
            let _ = probe(cx, limit, tail, ready).await;
            for frac in [0.5f32, 0.9, 0.1] {
                let _ = cx.update(|_, cx| {
                    if let Some(t) = tab(cx) {
                        let e = t.read(cx).editor().clone();
                        e.update(cx, |s, cx| {
                            let lines = s.text().lines_len();
                            let lh = s.line_height().unwrap_or(px(20.));
                            s.set_scroll_offset(gpui_kit::point(px(0.), -(lh * (lines as f32 * frac))), cx);
                        });
                    }
                });
                // 동기화 틱(120ms)이 구간 작업을 걸 때까지 잠깐 — 준비 판정이 그 전의 '준비됨'을 읽지 않게
                cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
                let p = probe(cx, limit, tail, ready).await;
                report(&format!("split editor scroll {:.0}%", frac * 100.0), &p);
                let s = cx.update(|_, cx| state(cx)).unwrap_or_default();
                mark(&format!("  state {s}"));
            }
            // 글자 입력 10번(80ms 간격), 마지막 뒤 준비까지
            let _ = cx.update(|window, cx| {
                if let Some(t) = tab(cx) {
                    let e = t.read(cx).editor().clone();
                    e.update(cx, |s, cx| {
                        let mid = s.text().len() / 10;
                        let at = s.text().line_start_offset(s.text().offset_to_point(mid).row);
                        s.set_selected_range(at..at, cx);
                        s.focus(window, cx);
                    });
                }
            });
            let (mut worst, mut total) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
            for _ in 0..10 {
                let t = Instant::now();
                cx.background_executor().timer(std::time::Duration::from_millis(80)).await;
                let late = t.elapsed().saturating_sub(std::time::Duration::from_millis(80));
                worst = worst.max(late);
                total += late;
                let _ = cx.update(|window, cx| {
                    if let Some(t) = tab(cx) {
                        let e = t.read(cx).editor().clone();
                        e.update(cx, |s, cx| {
                            let at = s.cursor();
                            s.apply_edits(vec![(at..at, "\u{AC00}".to_string())], window, cx);
                        });
                    }
                });
            }
            mark(&format!("probe typing 10 chars: UI late max {:.0} ms · sum {:.0} ms", worst.as_secs_f64() * 1000.0, total.as_secs_f64() * 1000.0));
            cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
            let p = probe(cx, limit, tail, ready).await;
            report("after typing (debounce → preview ready)", &p);
            // 탭 바꾸기: 새 빈 탭을 열고(미리보기만 보기 그대로) 큰 문서 탭으로 돌아오기 두 번
            let big = cx.update(|_, cx| crate::area::AreaHandle::get(cx).map_or(0, |a| a.read(cx).selected_index())).unwrap_or(0);
            let _ = cx.update(|window, cx| {
                if let Some(a) = crate::area::AreaHandle::get(cx) {
                    a.update(cx, |a, cx| a.add_new(window, cx));
                }
            });
            let other = cx.update(|_, cx| crate::area::AreaHandle::get(cx).map_or(0, |a| a.read(cx).selected_index())).unwrap_or(0);
            let _ = probe(cx, std::time::Duration::from_millis(800), Default::default(), |_| false).await;
            for (label, ix) in [("tab → big", big), ("tab → empty", other), ("tab → big again", big)] {
                let _ = cx.update(|window, cx| {
                    if let Some(a) = crate::area::AreaHandle::get(cx) {
                        a.update(cx, |a, cx| a.select(ix, window, cx));
                    }
                });
                // 빈 탭은 미리보기 블록이 없어 '준비'가 오지 않는다 — 정해진 시간만 잰다
                let p = if ix == other { probe(cx, std::time::Duration::from_millis(800), Default::default(), |_| false).await } else { probe(cx, limit, tail, ready).await };
                report(label, &p);
            }
            mark("drive preview: done");
            // 저장 안 한 글(입력 시험) 확인 없이 끝낸다
            std::process::exit(0);
        })
        .detach();
}

/// 측정용 자동 조작(추적이 켜졌고 `MDSTUDIO_TRACE_EDITOR=1` 일 때만): 지금 편집기를 끝까지 여러 번 굴린 뒤 가운데에서 글자를
/// 친다. 걸음마다 타이머가 얼마나 늦게 깨었는지(= UI 스레드가 막힌 시간)를 모아 단계마다 최대·평균을 적는다.
/// (예전 `drive_live` 는 실시간 미리보기 층을 켜고 껐다 — 그 기능은 2026-11-06 지웠고 굴리기·타자 측정만 남겼다.)
pub(crate) fn drive_editor(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    use gpui_kit::base::input::RopeExt as _;
    use gpui_kit::px;
    if !drive_allowed() || trace().is_none() || std::env::var_os("MDSTUDIO_TRACE_EDITOR").is_none() {
        return;
    }
    let step = std::time::Duration::from_millis(40);
    window
        .spawn(cx, async move |cx| {
            let editor = |cx: &mut gpui_kit::App| {
                crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).map(|t| t.read(cx).editor().clone())
            };
            mark("drive: editor");
            cx.background_executor().timer(std::time::Duration::from_millis(3000)).await;
            // 굴리기: 걸음마다 한 화면 남짓(줄 높이 × 45), 끝에 닿으면 처음으로 — 문서 크기에 맞춰 두 번 왕복 이상
            let (lines, lh) = cx
                .update(|_, cx| editor(cx).map(|e| (e.read(cx).text().lines_len(), e.read(cx).line_height().unwrap_or(px(20.)))))
                .ok()
                .flatten()
                .unwrap_or((0, px(20.)));
            let steps = std::env::var("MDSTUDIO_TRACE_STEPS").ok().and_then(|v| v.parse().ok()).unwrap_or((lines / 45 * 2).clamp(50, 1500));
            let (mut worst, mut total) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
            for i in 0..steps {
                let t = Instant::now();
                cx.background_executor().timer(step).await;
                let late = t.elapsed().saturating_sub(step);
                worst = worst.max(late);
                total += late;
                let y = lh * ((i * 45) % lines.max(1)) as f32;
                let _ = cx.update(|_, cx| {
                    if let Some(e) = editor(cx) {
                        e.update(cx, |s, cx| s.set_scroll_offset(gpui_kit::point(px(0.), -y), cx));
                    }
                });
            }
            mark(&format!("drive: scroll {steps} steps, UI late max {:.0} ms avg {:.1} ms", worst.as_secs_f64() * 1000.0, total.as_secs_f64() * 1000.0 / steps as f64));
            // 타자: 가운데 줄에서 60번
            let _ = cx.update(|window, cx| {
                if let Some(e) = editor(cx) {
                    e.update(cx, |s, cx| {
                        let mid = s.text().len() / 2;
                        let at = s.text().line_start_offset(s.text().offset_to_point(mid).row);
                        s.set_selected_range(at..at, cx);
                        s.focus(window, cx);
                    });
                }
            });
            let (mut worst, mut total) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
            let type_step = std::time::Duration::from_millis(80);
            let chars: usize = std::env::var("MDSTUDIO_TRACE_CHARS").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
            for _ in 0..chars {
                let t = Instant::now();
                cx.background_executor().timer(type_step).await;
                let late = t.elapsed().saturating_sub(type_step);
                worst = worst.max(late);
                total += late;
                let _ = cx.update(|window, cx| {
                    if let Some(e) = editor(cx) {
                        e.update(cx, |s, cx| {
                            let at = s.cursor();
                            s.apply_edits(vec![(at..at, "\u{AC00}".to_string())], window, cx);
                        });
                    }
                });
            }
            // 마지막 편집 뒤 배경 작업(목차·린트 등)까지 기다린 늦음도 본다
            for _ in 0..20 {
                let t = Instant::now();
                cx.background_executor().timer(type_step).await;
                let late = t.elapsed().saturating_sub(type_step);
                worst = worst.max(late);
                total += late;
            }
            mark(&format!("drive: typing {chars} chars, UI late max {:.0} ms avg {:.1} ms", worst.as_secs_f64() * 1000.0, total.as_secs_f64() * 1000.0 / (chars + 20) as f64));
            mark("drive: done");
        })
        .detach();
}

/// 화면 확인용(추적이 켜졌고 `MDSTUDIO_TRACE_COMMANDS=명령,명령…` 일 때만): 시작 1.5초 뒤부터 명령을 차례로(0.8초 간격) 실행한다 —
/// 대화상자·도구 창을 띄운 채 창을 캡처해 모양을 본다(2026-11-10). 메뉴에서 고른 것과 같은 길(`lumi_shell::dispatch`)이다.
pub(crate) fn drive_commands(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    let Some(list) = std::env::var("MDSTUDIO_TRACE_COMMANDS").ok().filter(|v| drive_allowed() && trace().is_some() && !v.trim().is_empty()) else { return };
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
            for id in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let ran = cx.update(|_, cx| lumi_shell::dispatch(cx, id).is_ok()).unwrap_or(false);
                mark(&format!("drive command {id}: {}", if ran { "dispatched" } else { "unknown command" }));
                cx.background_executor().timer(std::time::Duration::from_millis(800)).await;
            }
        })
        .detach();
}

/// 측정용(trace-drive, Windows): UI 가 1.5초 넘게 멎으면 그 순간 UI 스레드의 호출 스택을 로그에 적는다(2026-11-18, 큰 문서 타자 막힘 추적).
#[cfg(all(windows, feature = "trace-drive"))]
mod stall_sampler {
    use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering::Relaxed};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Diagnostics::Debug::*;
    use windows_sys::Win32::System::Threading::*;

    static BEAT: AtomicU64 = AtomicU64::new(0);
    static THREAD: AtomicIsize = AtomicIsize::new(0);

    fn now_ms() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
    }

    pub(super) fn beat() {
        BEAT.store(now_ms(), Relaxed);
    }

    pub(super) fn start() {
        unsafe {
            let h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, GetCurrentThreadId());
            THREAD.store(h as isize, Relaxed);
        }
        beat();
        std::thread::spawn(|| {
            let mut last_dump = Instant::now() - Duration::from_secs(60);
            let threshold = std::env::var("MDSTUDIO_STALL_MS").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(300);
            loop {
                std::thread::sleep(Duration::from_millis(100));
                let late = now_ms().saturating_sub(BEAT.load(Relaxed));
                if late > threshold && last_dump.elapsed() > Duration::from_millis(250) {
                    last_dump = Instant::now();
                    super::mark(&format!("stall stack (late {late} ms):
{}", capture()));
                }
            }
        });
    }

    fn capture() -> String {
        let mut out = String::new();
        unsafe {
            let th = THREAD.load(Relaxed) as HANDLE;
            let proc = GetCurrentProcess();
            static INIT: std::sync::Once = std::sync::Once::new();
            INIT.call_once(|| {
                SymSetOptions(SYMOPT_LOAD_LINES | SYMOPT_UNDNAME);
                let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| format!("{} ", d.display()))).unwrap_or_default();
                SymInitialize(proc, dir.as_ptr(), 1);
            });
            if SuspendThread(th) == u32::MAX {
                return "suspend failed".into();
            }
            #[repr(align(16))]
            struct Aligned(CONTEXT);
            let mut aligned: Aligned = std::mem::zeroed();
            let ctx = &mut aligned.0;
            ctx.ContextFlags = 0x10000B;
            if GetThreadContext(th, ctx) == 0 {
                let e = windows_sys::Win32::Foundation::GetLastError();
                ResumeThread(th);
                return format!("context failed (err {e}, handle {th:?})");
            }
            let mut frame: STACKFRAME64 = std::mem::zeroed();
            frame.AddrPC.Offset = ctx.Rip;
            frame.AddrPC.Mode = AddrModeFlat;
            frame.AddrFrame.Offset = ctx.Rbp;
            frame.AddrFrame.Mode = AddrModeFlat;
            frame.AddrStack.Offset = ctx.Rsp;
            frame.AddrStack.Mode = AddrModeFlat;
            let mut addrs = Vec::new();
            for _ in 0..40 {
                if StackWalk64(0x8664u32, proc, th, &mut frame, ctx as *mut CONTEXT as *mut _, None, Some(SymFunctionTableAccess64), Some(SymGetModuleBase64), None) == 0 {
                    break;
                }
                if frame.AddrPC.Offset == 0 {
                    break;
                }
                addrs.push(frame.AddrPC.Offset);
            }
            ResumeThread(th);
            // 해석은 다시 돌린 뒤에(멈춘 시간을 늘리지 않게)
            for a in addrs {
                let mut buf = vec![0u8; std::mem::size_of::<SYMBOL_INFO>() + 512];
                let sym = buf.as_mut_ptr() as *mut SYMBOL_INFO;
                (*sym).SizeOfStruct = std::mem::size_of::<SYMBOL_INFO>() as u32;
                (*sym).MaxNameLen = 511;
                let mut disp = 0u64;
                let name = if SymFromAddr(proc, a, &mut disp, sym) != 0 {
                    let n = std::slice::from_raw_parts((*sym).Name.as_ptr() as *const u8, (*sym).NameLen as usize);
                    String::from_utf8_lossy(n).into_owned()
                } else {
                    format!("{a:#x}")
                };
                let mut line: IMAGEHLP_LINE64 = std::mem::zeroed();
                line.SizeOfStruct = std::mem::size_of::<IMAGEHLP_LINE64>() as u32;
                let mut ld = 0u32;
                let loc = if SymGetLineFromAddr64(proc, a, &mut ld, &mut line) != 0 {
                    let f = std::ffi::CStr::from_ptr(line.FileName as *const _).to_string_lossy().into_owned();
                    format!(" ({f}:{})", line.LineNumber)
                } else {
                    String::new()
                };
                out.push_str(&format!("    {name}{loc}
"));
            }
            let _ = CloseHandle;
        }
        out
    }
}
