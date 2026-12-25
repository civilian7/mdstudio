//! 설치 폴더의 자료(`<실행 파일 폴더>\resources\<이름>`) — 경로를 정하는 **한 곳**(2026-11-20, docs/94 12.4·12.7).
//!
//! 큰 자료(D2Coding 글꼴·라이선스 전문·설명서·화면 문구 ftl·코드 강조 정의)는 실행 파일에 넣지 않고 여기서 읽는다. 규칙(사용자 방침):
//! - **릴리스 빌드는 실행 파일 옆 `resources\<이름>` 만** 본다. 내장 대체본도, 두 번째 경로도 없다
//!   (빌드한 PC 의 소스 경로를 믿지 않는다 — 기본 플러그인은 묻지 않고 실행된다).
//! - 디버그 빌드(`cargo run`·`cargo test`)만 실행 파일 옆에 없을 때 저장소의 원본 폴더([`Kind::source`])를 쓴다.
//! - 없으면 죽지 않는다: 로그를 남기고([`report_missing`]) 주 창이 뜬 뒤 「다시 설치하세요」 알림을 **한 번** 띄운다([`notify_missing`]).
//!   글꼴이 없으면 테마가 시스템 고정폭 글꼴을 고르고, 문구 파일이 없으면 키가 보이고, 설명서·라이선스는 그 창에서 안내한다.
//!
//! 패키지(`tools/package/mdstudio-msix.ps1`)가 같은 이름의 폴더를 실행 파일 옆 `resources\` 에 복사한다.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::{App, Window};

/// 설치 폴더 `resources\` 아래 자료 묶음.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// D2Coding Regular·Bold(`font_install`).
    Fonts,
    /// 화면 문구 `i18n\<언어>\*.ftl`(`main::load_catalogs`).
    I18n,
    /// 사용 설명서 `help\<언어>\*.md`(`ext::help`).
    Help,
    /// 오픈소스 라이선스 목록·전문(`manage::licenses`).
    Licenses,
    /// 이용약관 HTML(`manage::licenses::terms_path`).
    Legal,
    /// 버전 히스토리(`manage::licenses::history_text`).
    History,
    /// 코드 강조 정의 JSON(`lumi_highlight` — 델파이 TextEditor 정의 125종).
    Highlight,
    /// 기본 플러그인(`ext::scripts_ui::builtin_folder`).
    Plugins,
    /// 기본 자료 묶음(`ext::data_pack`).
    Packs,
    /// 플러그인 예제 문서(`ext::plugin_samples`).
    PluginSamples,
    /// 설명서 「따라하기」 연습 파일 `tutorials\<편>\<언어>\`(`ext::tutorials`).
    Tutorials,
}

impl Kind {
    /// 시작 때 있는지 보는 묶음(모두 패키지에 든다).
    pub(crate) const ALL: [Kind; 11] = [
        Kind::Fonts,
        Kind::I18n,
        Kind::Help,
        Kind::Licenses,
        Kind::Legal,
        Kind::History,
        Kind::Highlight,
        Kind::Plugins,
        Kind::Packs,
        Kind::PluginSamples,
        Kind::Tutorials,
    ];

    /// `resources\` 아래 폴더 이름.
    pub(crate) fn folder(self) -> &'static str {
        match self {
            Kind::Fonts => "fonts",
            Kind::I18n => "i18n",
            Kind::Help => "help",
            Kind::Licenses => "licenses",
            Kind::Legal => "legal",
            Kind::History => "history",
            Kind::Highlight => "highlight",
            Kind::Plugins => "plugins",
            Kind::Packs => "packs",
            Kind::PluginSamples => "plugin-samples",
            Kind::Tutorials => "tutorials",
        }
    }

    /// 저장소의 원본 폴더(디버그 빌드·시험만 쓴다). 패키지 스크립트가 복사하는 원본과 같다.
    pub(crate) fn source(self) -> PathBuf {
        let app = Path::new(env!("CARGO_MANIFEST_DIR"));
        match self {
            // SQLStudio 와 같은 파일(OFL 고지 `D2Coding-OFL.txt` 도 이 폴더)
            Kind::Fonts => app.join("assets/fonts"),
            Kind::Highlight => app.join("../../crates/core/highlight/defs"),
            k => app.join("resources").join(k.folder()),
        }
    }
}

/// 실행 파일 옆 `resources` 폴더(있든 없든).
pub(crate) fn installed_root() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("resources")))
}

/// 자료 폴더: 실행 파일 옆 `resources\<이름>`. 디버그 빌드는 그것이 없을 때 저장소 원본. 없으면 `None`.
pub(crate) fn dir(kind: Kind) -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(over) = TEST_ROOT.with(|t| t.borrow().clone()) {
        return over.map(|r| r.join(kind.folder())).filter(|p| p.is_dir());
    }
    let installed = installed_root().map(|r| r.join(kind.folder())).filter(|p| p.is_dir());
    if cfg!(debug_assertions) {
        return installed.or_else(|| Some(kind.source()).filter(|p| p.is_dir()));
    }
    installed
}

#[cfg(test)]
thread_local! {
    /// 시험: 이 스레드의 `resources` 뿌리를 바꾼다(`Some(None)` = 자료가 하나도 없는 설치).
    static TEST_ROOT: std::cell::RefCell<Option<Option<PathBuf>>> = const { std::cell::RefCell::new(None) };
}

/// 시험: 이 스레드의 `resources` 뿌리(`None` = 원래대로, `Some(None)` = 없음).
#[cfg(test)]
pub(crate) fn set_root_for_test(root: Option<Option<PathBuf>>) {
    TEST_ROOT.with(|t| *t.borrow_mut() = root);
}

/// 없어서 못 읽은 자료(로그는 한 번씩).
static MISSING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// 「다시 설치하세요」 알림을 이미 띄웠다.
static NOTIFIED: AtomicBool = AtomicBool::new(false);

/// 자료가 없거나 읽지 못했다: 로그(같은 것은 한 번) + 시작 뒤 알림 목록에 올린다. `what` 은 경로나 묶음 이름.
pub(crate) fn report_missing(what: &str) {
    let mut m = MISSING.lock().unwrap_or_else(|e| e.into_inner());
    if m.insert(what.to_string()) {
        log::error!("설치 자료가 없다(다시 설치 필요): {what}");
    }
}

/// 지금까지 없다고 보고된 자료.
pub(crate) fn missing() -> Vec<String> {
    MISSING.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
}

/// 시작할 때: 패키지에 드는 자료 폴더가 모두 있는지 본다(폴더 존재만 — 몇 μs). 없는 것은 [`report_missing`].
pub(crate) fn check_at_start() {
    for k in Kind::ALL {
        if dir(k).is_none() {
            report_missing(&format!("resources\\{}", k.folder()));
        }
    }
}

/// 알림 글. 문구 카탈로그(ftl)도 밖에 있으므로 그것이 없을 때는 한·영을 함께 적은 글을 쓴다.
pub(crate) fn message(list: &[String]) -> String {
    let files = list.join(", ");
    if lumi_i18n::global().has("resources.missing") {
        lumi_i18n::t!("resources.missing", files = files)
    } else {
        format!("MDStudio 프로그램 파일 일부가 없습니다. 다시 설치하세요. / Some MDStudio program files are missing. Please reinstall. ({files})")
    }
}

/// 없는 자료가 있으면 「다시 설치하세요」 알림을 띄운다 — 실행마다 한 번(주 창이 뜬 뒤 `launch` 가 부른다).
pub(crate) fn notify_missing(window: &mut Window, cx: &mut App) {
    let list = missing();
    if list.is_empty() || NOTIFIED.swap(true, Ordering::SeqCst) {
        return;
    }
    window.push_notification(Notification::error(message(&list)).autohide(false), cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_and_test_builds_find_every_kind_in_the_repository() {
        for k in Kind::ALL {
            assert!(k.source().is_dir(), "{k:?}: {}", k.source().display());
            assert_eq!(dir(k).as_deref().map(std::fs::canonicalize).and_then(Result::ok), std::fs::canonicalize(k.source()).ok(), "{k:?}");
        }
    }

    #[test]
    fn missing_install_is_reported_not_fatal() {
        let empty = tempfile::tempdir().unwrap();
        set_root_for_test(Some(Some(empty.path().to_path_buf())));
        assert!(Kind::ALL.iter().all(|k| dir(*k).is_none()));
        std::fs::create_dir_all(empty.path().join("help")).unwrap();
        assert_eq!(dir(Kind::Help), Some(empty.path().join("help")));
        set_root_for_test(Some(None));
        assert!(dir(Kind::Fonts).is_none());
        set_root_for_test(None);
        report_missing("resources\\시험");
        assert!(missing().iter().any(|m| m == "resources\\시험"));
        // 카탈로그가 없을 때도 알림 글은 한·영으로 읽힌다
        assert!(message(&["x".into()]).contains('x'));
    }
}
