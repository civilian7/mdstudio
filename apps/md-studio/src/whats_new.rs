//! 업데이트 뒤 「새 기능」 알림(2026-11-19). 스토어가 백그라운드에서 새 버전을 깔면 사용자는 바뀐 줄 모른다 —
//! 시작할 때 지난 실행 버전(데이터 폴더 `last-version.txt`)과 지금 버전을 견주어, 올라갔으면 그 버전의 변경 내역 몇 줄을
//! 알림으로 보이고 누르면 프로그램 정보 창(전체 히스토리)을 연다. 처음 설치·같은 버전·내려간 버전·데이터 폴더 없음(격리 저장 끔)은
//! 알리지 않는다. 스토어 API 를 쓰지 않으므로 스토어 밖 zip 판에도 그대로 동작한다.

use std::path::Path;

use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use lumi_i18n::t;

const FILE: &str = "last-version.txt";
/// 알림에 보일 변경 내역 줄 수(넘치면 「…」).
const MAX_ITEMS: usize = 3;

/// 지난 실행 버전과 지금 버전으로 정한 할 일.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// 기록이 없다(처음 설치·데이터 폴더를 지웠다): 기록만 한다.
    FirstRun,
    /// 같은 버전.
    Same,
    /// 올라갔다: 알린다.
    Updated,
    /// 내려갔다(이전 판으로 되돌림): 기록만 한다.
    Downgraded,
}

/// `x.y.z` 를 숫자 묶음으로(모르는 조각은 0).
fn parse(v: &str) -> Vec<u64> {
    v.trim().split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect()
}

pub(crate) fn decide(prev: Option<&str>, current: &str) -> Decision {
    let Some(prev) = prev.map(str::trim).filter(|p| !p.is_empty()) else { return Decision::FirstRun };
    let (a, b) = (parse(prev), parse(current));
    let n = a.len().max(b.len());
    let pad = |v: &[u64]| (0..n).map(|i| v.get(i).copied().unwrap_or(0)).collect::<Vec<_>>();
    match pad(&a).cmp(&pad(&b)) {
        std::cmp::Ordering::Equal => Decision::Same,
        std::cmp::Ordering::Less => Decision::Updated,
        std::cmp::Ordering::Greater => Decision::Downgraded,
    }
}

/// 히스토리 글(`## 버전` 머리 + `- 항목` 줄)에서 그 버전의 항목들.
pub(crate) fn items_of(history: &str, version: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in history.lines() {
        let line = line.trim();
        if let Some(head) = line.strip_prefix("## ") {
            if inside {
                break;
            }
            inside = head.trim() == version;
            continue;
        }
        if inside && let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            let item = item.trim();
            if !item.is_empty() {
                out.push(item.to_string());
            }
        }
    }
    out
}

/// 알림 본문: 항목 앞 몇 줄(넘치면 「…」), 없으면 빈 글.
pub(crate) fn summary(items: &[String]) -> String {
    let mut lines: Vec<String> = items.iter().take(MAX_ITEMS).map(|i| format!("• {i}")).collect();
    if items.len() > MAX_ITEMS {
        lines.push("…".into());
    }
    lines.join("\n")
}

/// 폴더의 기록을 읽고 지금 버전으로 바꿔 쓴 뒤 할 일을 돌려준다(쓰기 실패는 기록만 하고 알림은 그대로).
pub(crate) fn check_in(dir: &Path, current: &str) -> Decision {
    let path = dir.join(FILE);
    let prev = std::fs::read_to_string(&path).ok();
    let decision = decide(prev.as_deref(), current);
    if decision != Decision::Same {
        let _ = std::fs::create_dir_all(dir);
        if let Err(e) = lumi_atomic::atomic_write(&path, current.as_bytes()) {
            log::warn!("지난 실행 버전 기록 실패: {e}");
        }
    }
    decision
}

/// 주 창이 뜬 뒤: 버전이 올라갔으면 알린다.
pub(crate) fn notify(window: &mut Window, cx: &mut App) {
    let Some(dir) = crate::data_dir() else { return };
    let current = env!("CARGO_PKG_VERSION");
    if check_in(&dir, current) != Decision::Updated {
        return;
    }
    show(current, &crate::manage::licenses::history_text(), window, cx);
}

/// 알림을 띄운다(시험이 직접 부른다).
pub(crate) fn show(version: &str, history: &str, window: &mut Window, cx: &mut App) {
    let body = summary(&items_of(history, version));
    let message = if body.is_empty() { t!("mdsys.whats_new.message_empty").to_string() } else { format!("{body}\n{}", t!("mdsys.whats_new.more")) };
    window.push_notification(
        Notification::info(message)
            .title(t!("mdsys.whats_new.title", version = version))
            .autohide(false)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(lumi_shell::actions::ShowAbout), cx)),
        cx,
    );
}

#[cfg(test)]
mod tests {
    // `gpui_kit::*` 의 `test` 매크로가 아니라 표준 `#[test]`
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn decides_by_version_order() {
        assert_eq!(decide(None, "1.0.0"), Decision::FirstRun);
        assert_eq!(decide(Some("  \n"), "1.0.0"), Decision::FirstRun);
        assert_eq!(decide(Some("1.0.0\n"), "1.0.0"), Decision::Same);
        assert_eq!(decide(Some("1.0"), "1.0.0"), Decision::Same);
        assert_eq!(decide(Some("1.0.0"), "1.0.1"), Decision::Updated);
        assert_eq!(decide(Some("1.9.0"), "1.10.0"), Decision::Updated, "숫자로 견준다(글자 순 아님)");
        assert_eq!(decide(Some("2.0.0"), "1.9.9"), Decision::Downgraded);
    }

    #[test]
    fn picks_the_items_of_one_version() {
        let h = "# MDStudio 버전 히스토리\n\n## 1.0.2\n- 셋\n\n## 1.0.1\n- 하나\n* 둘\n-  \n\n## 1.0.0\n- 첫 출시\n";
        assert_eq!(items_of(h, "1.0.1"), vec!["하나", "둘"]);
        assert_eq!(items_of(h, "1.0.2"), vec!["셋"]);
        assert!(items_of(h, "9.9.9").is_empty());
        let many: Vec<String> = (1..=5).map(|i| format!("항목 {i}")).collect();
        let s = summary(&many);
        assert_eq!(s.lines().count(), MAX_ITEMS + 1);
        assert!(s.starts_with("• 항목 1") && s.ends_with('…'));
        assert_eq!(summary(&[]), "");
    }

    #[test]
    fn records_the_version_and_reports_updates_once() {
        let dir = std::env::temp_dir().join(format!("mdstudio-whats-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(check_in(&dir, "1.0.0"), Decision::FirstRun);
        assert_eq!(check_in(&dir, "1.0.0"), Decision::Same);
        assert_eq!(check_in(&dir, "1.0.1"), Decision::Updated);
        assert_eq!(check_in(&dir, "1.0.1"), Decision::Same, "한 번만 알린다");
        assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "1.0.1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
