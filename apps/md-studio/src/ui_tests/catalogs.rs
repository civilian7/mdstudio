//! 문구 카탈로그: 모든 등록 명령·메뉴 경로에 ko/en 문구가 있고, ko 와 en 키가 같다.

use std::collections::BTreeSet;

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;

/// 앱 + 셸 카탈로그를 실은 독립 문구 상자(전역 카탈로그 세대를 올리지 않는다).
fn all_catalogs(active: &str) -> lumi_i18n::I18n {
    let i18n = lumi_i18n::I18n::with_shared(active);
    for (l, n, t) in lumi_shell::SHELL_CATALOGS {
        i18n.add_ftl(l, n, t).unwrap();
    }
    for (l, n, t) in crate::app_catalogs() {
        i18n.add_ftl(l, n, t).unwrap_or_else(|e| panic!("{l}/{n}: {e}"));
    }
    i18n
}

/// 모든 명령 제목(`action-<id>`)과 메뉴·하위 메뉴·팝업 경로(`menu-<경로>`)의 문구가 ko 에 있고, en 이 ko 와 같은 키를 갖는다.
#[test]
fn registry_and_catalogs_are_complete() {
    let reg = build_registry().unwrap();
    let ko = all_catalogs("ko");
    let mut missing = Vec::new();
    let mut menus: BTreeSet<String> = BTreeSet::new();
    for spec in reg.specs() {
        if !ko.has(&spec.title_key()) {
            missing.push(spec.title_key());
        }
        for p in spec.menu_placements() {
            let parts: Vec<&str> = p.path.split('/').collect();
            for i in 1..=parts.len() {
                menus.insert(parts[..i].join("/"));
            }
        }
    }
    // 메뉴 경로(옮긴 하위 메뉴는 옛 경로의 문구 — 레지스트리가 고른다): 번역이 없으면 경로 마지막 마디가 그대로 나온다
    for m in menus.iter().cloned().chain(reg.menu_paths()) {
        let last = m.rsplit('/').next().unwrap_or(&m).to_string();
        if reg.menu_title(&m, &ko) == last {
            missing.push(lumi_shell::registry::menu_title_key(&m));
        }
    }
    assert!(missing.is_empty(), "문구 없음 {}개:\n{}", missing.len(), missing.join("\n"));

    // en 은 ko 와 키가 같다(빠진 키·남는 키 없음)
    let report = ko.coverage("ko", "en");
    assert!(
        report.is_complete(),
        "en 빠짐 {}개: {:?}\nen 남음 {}개: {:?}",
        report.missing.len(),
        report.missing,
        report.extra.len(),
        report.extra
    );
}
