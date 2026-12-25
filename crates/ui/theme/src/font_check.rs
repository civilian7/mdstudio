//! 고정폭 글꼴 판정(설정 > 편집기 글꼴 고르기 창의 「고정폭 글꼴만 보기」 거르기, 2026-11-08).
//!
//! **판정 방식**: 글꼴 하나를 GPUI 텍스트 시스템으로 열어(`TextSystem::resolve_font`) 폭이 서로 다른 ASCII 글자들
//! ([`PROBE`]: `i l I W M m . , 0 1 _ @`)의 진행 폭(`advance`)이 모두 같은지 본다. 허용 오차는 가장 넓은 폭의
//! [`TOLERANCE`](1%) — 고정폭 글꼴은 정확히 같고, 비례 폭 글꼴은 `i`·`W` 가 두세 배 차이 난다.
//!
//! - **ASCII 기준**: 한글·한자(전각)는 보통 영문 칸의 두 배라(D2Coding·굴림체·바탕체 …) 전각 글자는 보지 않는다.
//!   편집기 열 맞춤도 "반각 1칸·전각 2칸"을 전제로 하므로 전각 폭이 2배인 글꼴도 고정폭으로 친다.
//! - **열지 못한 글꼴은 고정폭 아님**: 이름으로 열리지 않아 대체 글꼴(fallback)로 풀리면, 글자가 없어(진행 폭 오류)
//!   판정에 실패하면 `false` 다.
//! - **빈 글리프 막기**: Windows DirectWrite 는 없는 글자를 오류 없이 `.notdef`(같은 글리프)로 돌려준다. 그러면 기호 글꼴
//!   (Wingdings …)도 "모두 같은 폭"이 된다. `i` 와 `W` 의 글자 상자(typographic bounds)가 똑같으면 같은 글리프로 보고
//!   고정폭이 아니라고 한다.
//!
//! 판정은 글꼴마다 글자 몇 개의 폭만 읽어 가볍지만(글꼴 수백 개를 한 번에 볼 때 [측정]은 시험 `scan_this_pc` 참고),
//! 처음 여는 글꼴은 플랫폼이 글꼴 파일을 연다. 그래서 한 번 판정한 결과는 앱 전역 캐시([`MonospaceCache`])에 둔다.
//! 여러 글꼴을 한꺼번에 볼 때는 [`scan_monospace`]가 배경 스레드에서 조금씩 판정해 캐시를 채운다
//! (`TextSystem` 은 `Send + Sync`). SQLStudio·eGovStudio 도 같은 함수를 쓸 수 있다.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{App, Bounds, Global, Pixels, TextSystem, font, px};

/// 판정에 쓰는 글자: 비례 폭 글꼴에서 폭이 가장 크게 갈리는 좁은 글자(`i l I . , 1`)·넓은 글자(`W M m @`)·숫자·밑줄.
pub const PROBE: [char; 12] = ['i', 'l', 'I', 'W', 'M', 'm', '.', ',', '0', '1', '_', '@'];

/// 허용 오차: 가장 넓은 진행 폭의 1%.
pub const TOLERANCE: f32 = 0.01;

/// 판정할 때의 글자 크기(폭 비율만 보므로 크기는 아무래도 된다 — 반올림 오차가 작게 크게).
const PROBE_SIZE: f32 = 100.0;

/// 진행 폭들이 모두 같은가(허용 오차 [`TOLERANCE`]). 비었거나 0 이하·NaN 이 있으면 `false`.
pub fn same_advances(advances: &[f32]) -> bool {
    if advances.is_empty() || advances.iter().any(|a| !a.is_finite() || *a <= 0.0) {
        return false;
    }
    let max = advances.iter().copied().fold(f32::MIN, f32::max);
    let min = advances.iter().copied().fold(f32::MAX, f32::min);
    max - min <= max * TOLERANCE
}

/// 이름 하나를 판정한다(캐시 없이). 배경 스레드에서 불러도 된다.
pub fn is_monospace_in(ts: &TextSystem, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    let id = ts.resolve_font(&font(name.to_string()));
    // 이름으로 못 열고 대체 글꼴로 풀렸으면(대체 글꼴 자신의 이름이 아니면) 판정하지 않는다
    if let Some(got) = ts.get_font_for_id(id)
        && !got.family.eq_ignore_ascii_case(name)
        && ts.resolve_font(&font(MISSING_FAMILY)) == id
    {
        return false;
    }
    let size = px(PROBE_SIZE);
    let mut advances = Vec::with_capacity(PROBE.len());
    for ch in PROBE {
        match ts.advance(id, size, ch) {
            Ok(a) => advances.push(a.width.as_f32()),
            Err(_) => return false,
        }
    }
    if !same_advances(&advances) {
        return false;
    }
    // 없는 글자가 `.notdef` 하나로 모인 글꼴(기호 글꼴)은 글자 상자가 모두 같다
    let bounds = |ch| ts.typographic_bounds(id, size, ch).ok();
    distinct_glyphs(bounds('i'), bounds('W'))
}

/// 두 글자 상자가 서로 다른 글리프로 보이는가(둘 다 읽혀야 한다).
fn distinct_glyphs(a: Option<Bounds<Pixels>>, b: Option<Bounds<Pixels>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a != b,
        _ => false,
    }
}

/// 어떤 글꼴에도 없을 이름(대체 글꼴이 무엇으로 풀리는지 알아볼 때).
const MISSING_FAMILY: &str = "\u{1}lumi-no-such-font";

/// 판정 결과 캐시(앱 전역, 이름은 소문자 키). 앱이 도는 동안만 둔다.
#[derive(Default)]
pub struct MonospaceCache {
    known: HashMap<String, bool>,
    /// 배경 판정이 도는 중인가(같은 일을 두 번 시작하지 않게).
    scanning: bool,
}

impl Global for MonospaceCache {}

impl MonospaceCache {
    fn key(name: &str) -> String {
        name.trim().to_lowercase()
    }
}

/// 이미 판정한 결과(없으면 `None`).
pub fn cached_monospace(cx: &App, name: &str) -> Option<bool> {
    cx.try_global::<MonospaceCache>().and_then(|c| c.known.get(&MonospaceCache::key(name)).copied())
}

/// 고정폭 글꼴인가(캐시에 없으면 지금 판정해 넣는다). 한두 개를 볼 때 쓴다 — 목록 전체는 [`scan_monospace`].
pub fn is_monospace_font(cx: &mut App, name: &str) -> bool {
    if let Some(v) = cached_monospace(cx, name) {
        return v;
    }
    let v = is_monospace_in(cx.text_system(), name);
    cx.default_global::<MonospaceCache>().known.insert(MonospaceCache::key(name), v);
    v
}

/// 판정 결과를 직접 넣는다(이미 아는 값·시험. 시험 플랫폼의 `NoopTextSystem` 에는 실제 글꼴이 없다).
pub fn set_cached_monospace(cx: &mut App, name: &str, mono: bool) {
    cx.default_global::<MonospaceCache>().known.insert(MonospaceCache::key(name), mono);
}

/// 배경 판정이 도는 중인가.
pub fn monospace_scan_running(cx: &App) -> bool {
    cx.try_global::<MonospaceCache>().is_some_and(|c| c.scanning)
}

/// 한 번에 판정하는 글꼴 수(배경 스레드에서). 묶음마다 캐시를 채우고 `on_progress` 를 부른다.
const SCAN_CHUNK: usize = 24;

/// `names` 중 아직 판정하지 않은 글꼴을 배경 스레드에서 묶음([`SCAN_CHUNK`])마다 판정해 캐시를 채운다.
/// 묶음마다(그리고 끝에) `on_progress` 를 UI 스레드에서 부른다(화면을 다시 그리게). 이미 도는 중이면 아무것도 안 한다.
pub fn scan_monospace(cx: &mut App, names: Vec<String>, on_progress: impl Fn(&mut App) + 'static) {
    let todo: Vec<String> = names.into_iter().filter(|n| cached_monospace(cx, n).is_none()).collect();
    if todo.is_empty() || monospace_scan_running(cx) {
        return;
    }
    let ts: Arc<TextSystem> = cx.text_system().clone();
    cx.default_global::<MonospaceCache>().scanning = true;
    cx.spawn(async move |cx| {
        for chunk in todo.chunks(SCAN_CHUNK) {
            let chunk = chunk.to_vec();
            let ts = ts.clone();
            let done: Vec<(String, bool)> = cx
                .background_executor()
                .spawn(async move {
                    chunk
                        .into_iter()
                        .map(|n| {
                            let v = is_monospace_in(&ts, &n);
                            (n, v)
                        })
                        .collect()
                })
                .await;
            cx.update(|cx| {
                let cache = cx.default_global::<MonospaceCache>();
                for (n, v) in done {
                    cache.known.insert(MonospaceCache::key(&n), v);
                }
                on_progress(cx);
            });
        }
        cx.update(|cx| {
            cx.default_global::<MonospaceCache>().scanning = false;
            on_progress(cx);
        });
    })
    .detach();
}

/// 고르기 목록에 낼 설치 글꼴 이름: 세로쓰기용(`@` 로 시작)·빈 이름 빼고, 대소문자 무시 정렬·중복 제거.
pub fn font_choices(installed: Vec<String>) -> Vec<String> {
    let mut names: Vec<String> = installed.into_iter().filter(|n| !n.trim().is_empty() && !n.starts_with('@')).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_advances_tolerance() {
        assert!(same_advances(&[60.0; 12]));
        assert!(same_advances(&[60.0, 60.3, 59.8]), "1% 안");
        assert!(!same_advances(&[60.0, 61.0]), "1% 넘음");
        assert!(!same_advances(&[22.0, 94.0, 55.0]), "비례 폭(i·W·m)");
        assert!(!same_advances(&[]));
        assert!(!same_advances(&[0.0, 0.0]));
        assert!(!same_advances(&[f32::NAN, 60.0]));
    }

    #[test]
    fn choices_skip_vertical_and_dedup() {
        let got = font_choices(vec!["b".into(), "@Gulim".into(), "A".into(), "a".into(), " ".into(), "Gulim".into()]);
        assert_eq!(got, vec!["A", "b", "Gulim"]);
    }

    /// 실제 플랫폼 텍스트 시스템(Windows DirectWrite·macOS Core Text·Linux)으로 번들 D2Coding 은 고정폭,
    /// 비례 폭 시스템 글꼴은 아님. 시험 플랫폼(NoopTextSystem)은 글꼴이 없어 실제 플랫폼을 만든다.
    #[test]
    #[cfg(target_os = "windows")]
    fn real_fonts_on_this_platform() {
        let ts = real_text_system();
        let d2 = include_bytes!("../../../../apps/md-studio/assets/fonts/D2Coding-Regular.ttf");
        ts.add_fonts(vec![std::borrow::Cow::Borrowed(d2.as_slice())]).unwrap();
        assert!(is_monospace_in(&ts, "D2Coding"), "번들 D2Coding 은 고정폭");
        let installed = ts.all_font_names();
        for name in ["Consolas", "Courier New", "Cascadia Mono"] {
            if installed.iter().any(|n| n == name) {
                assert!(is_monospace_in(&ts, name), "{name}");
            }
        }
        for name in ["Segoe UI", "Arial", "Malgun Gothic", "Times New Roman"] {
            if installed.iter().any(|n| n == name) {
                assert!(!is_monospace_in(&ts, name), "{name} 은 비례 폭");
            }
        }
        // 기호 글꼴(없는 글자 = 같은 .notdef)은 고정폭이 아니다
        if installed.iter().any(|n| n == "Wingdings") {
            assert!(!is_monospace_in(&ts, "Wingdings"));
        }
        assert!(!is_monospace_in(&ts, "lumi 없는 글꼴 이름"), "열지 못한 글꼴");
        assert!(!is_monospace_in(&ts, ""));
    }

    /// 이 PC 의 모든 글꼴을 판정해 고정폭 목록과 걸린 시간을 찍는다:
    /// `cargo test -p lumi-theme --lib scan_this_pc -- --ignored --nocapture`
    #[test]
    #[ignore]
    #[cfg(target_os = "windows")]
    fn scan_this_pc() {
        let ts = real_text_system();
        let names = font_choices(ts.all_font_names());
        let t = std::time::Instant::now();
        let mono: Vec<&String> = names.iter().filter(|n| is_monospace_in(&ts, n)).collect();
        let first = t.elapsed();
        let t = std::time::Instant::now();
        let again = names.iter().filter(|n| is_monospace_in(&ts, n)).count();
        let second = t.elapsed();
        println!("글꼴 {}개, 고정폭 {}개, 처음 {first:?}, 두 번째(글꼴 열린 뒤) {second:?}", names.len(), mono.len());
        assert_eq!(again, mono.len());
        for n in mono {
            println!("  {n}");
        }
    }

    #[cfg(target_os = "windows")]
    fn real_text_system() -> TextSystem {
        let platform = gpui_kit::platform::current_platform(false);
        TextSystem::new(platform.text_system())
    }
}
