//! 도움말 > 업데이트 확인(원본 `LumiMD.Updater`·`UpdateDialog`·`VersionSource`). `lumi-update` 의 GitHub 릴리스 조회를 쓴다.
//!
//! - 저장소는 [`DEFAULT_GITHUB_REPO`](공개 저장소의 Releases). 설정 `[update] github_repo`(`owner/repo`)에 적으면 그 저장소를 본다.
//! - 확인은 읽기만 한다(보내는 정보는 `User-Agent: MDStudio/<판>` 뿐). 새 판이면 카드: [업데이트] · [보류] · [건너뛰기].
//! - 시작할 때 확인은 `[update] auto_check`(기본 켬), 실행마다 한 번. 개발·격리 실행은 시작할 때 확인하지 않는다.
//! - 내려받기·검증·적용은 `update_install.rs`(`lumi-update` 를 앱 이름 `MDStudio`로): 앱에 넣은 공개 키
//!   [`DEFAULT_PUBLIC_KEYS`](+ 설정 `[update] public_key` 의 추가 키)로 서명(`SHA256SUMS.sig`)이 검증된 릴리스만 내려받아 바꾼다.
//!   릴리스 노트는 카드 안 Markdown 보기.

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::ext::ext_prefs::{ext, update_ext};

gpui_kit::actions!(md_update, [CheckUpdate]);

/// 기본 릴리스 저장소(공개 저장소 — 소스와 Releases 가 같이 있다).
pub(crate) const DEFAULT_GITHUB_REPO: &str = "civilian7/mdstudio";

/// 앱에 넣은 릴리스 서명 공개 키(Ed25519, base64). 키 ID `3cc543ec25b3b46e`. 개인 키는 저장소 밖에 있다
/// (`tools/release/mdstudio-release.ps1 -SigningKey <경로>`). 키를 바꿀 때는 새 키를 **더한** 판을 옛 키로 서명해 먼저 낸다.
pub(crate) const DEFAULT_PUBLIC_KEYS: &[&str] = &["HVhMC+vshV48bePQ0UAYNfxZ7lNv04On1WqYf+Hf4F0="];

/// 확인할 저장소: 설정에 적은 것, 비었으면 기본 저장소. 시험은 기본 저장소를 쓰지 않는다(네트워크 없음 — 비면 확인하지 않는다).
pub(crate) fn effective_repo(user: &str) -> String {
    let user = user.trim();
    if !user.is_empty() {
        user.to_string()
    } else if cfg!(test) {
        String::new()
    } else {
        DEFAULT_GITHUB_REPO.to_string()
    }
}

/// 서명 검증에 쓸 공개 키들: 내장 키는 늘 믿고 설정의 키는 **더한다**(설정으로 검사를 끄거나 키를 바꿔치기할 수 없다).
/// 틀린 조각은 버린다. 하나도 없으면 `None`.
pub(crate) fn effective_public_keys(builtin: &[&str], user: &str) -> Option<String> {
    let mut keys: Vec<String> = Vec::new();
    for part in builtin.iter().copied().chain(user.split(|c: char| c.is_whitespace() || c == ',' || c == ';')) {
        if !part.is_empty() && lumi_update::PublicKey::parse(part).is_ok() && !keys.iter().any(|k| k == part) {
            keys.push(part.to_string());
        }
    }
    (!keys.is_empty()).then(|| keys.join(" "))
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("help.check_update", CheckUpdate).icon(gpui_kit::assets::IconName::Download).menu(menus::HELP, 800))
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &CheckUpdate, cx| check(true, cx));
    crate::update_install::on_start(cx);
    // AI 다리(`--mcp`)·주소(`--uri`)로 뜬 실행에서는 묻지 않는다(원본 MainForm, 6차 B)
    // 개발·격리 실행(디버그 빌드, 설정 폴더를 바꾼 실행)은 시작할 때 스스로 바깥에 묻지 않는다
    if ext(cx).update.auto_check && !crate::start_mode::automated(cx) && !crate::package::dev_or_isolated_run() {
        cx.defer(|cx| check(false, cx));
    }
}

/// 새 판인가(지금 판보다 크고, 건너뛴 판이 아님).
pub(crate) fn is_newer(current: &str, latest: &str, skipped: &str) -> bool {
    let (Ok(cur), Ok(new)) = (lumi_update::parse_version(current), lumi_update::parse_version(latest)) else { return false };
    new > cur && skipped.trim() != new.to_string()
}

/// 확인한다. `manual` 이면 결과(최신·오류·저장소 없음)를 늘 알린다.
fn check(manual: bool, cx: &mut App) {
    let u = ext(cx).update;
    let repo = effective_repo(&u.github_repo);
    if repo.is_empty() {
        if manual {
            crate::with_window(cx, |window, cx| window.push_notification(Notification::info(t!("update.no_repo")), cx));
        }
        return;
    }
    let key = effective_public_keys(DEFAULT_PUBLIC_KEYS, &u.public_key);
    let mut opts = lumi_update::github::GithubOptions::new(&repo, false, key);
    opts.app = crate::update_install::APP;
    let job = crate::ext::ai_ui::runtime().spawn(async move { lumi_update::github::check(&opts, env!("CARGO_PKG_VERSION")).await });
    let skipped = u.skip_version.clone();
    cx.spawn(async move |cx| {
        let result = job.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()));
        cx.update(|cx| {
            crate::with_window(cx, move |window, cx| match result {
                Ok(f) if is_newer(env!("CARGO_PKG_VERSION"), &f.release.version.to_string(), if manual { "" } else { &skipped }) => show(f, window, cx),
                Ok(_) => {
                    if manual {
                        window.push_notification(Notification::success(t!("update.latest", version = env!("CARGO_PKG_VERSION"))), cx);
                    }
                }
                Err(e) => {
                    if manual {
                        window.push_notification(Notification::error(t!("update.error", error = e)), cx);
                    } else {
                        log::info!("업데이트 확인 실패: {e}");
                    }
                }
            });
        });
    })
    .detach();
}

/// 새 판 대화상자(원본 `UpdateDialog`)를 시험이 직접 연다 — 네트워크 없이 만든 릴리스로.
#[cfg(test)]
pub(crate) fn show_for_test(version: &str, body: &str, window: &mut Window, cx: &mut App) {
    let release = lumi_update::github::Release {
        tag: format!("v{version}"),
        version: lumi_update::parse_version(version).expect("판"),
        name: None,
        body: body.to_string(),
        html_url: Some("https://github.com/o/r/releases/tag/v9".into()),
        published: None,
        prerelease: false,
        assets: Vec::new(),
    };
    show(lumi_update::github::GithubFetched { release, zip: None, sha256: None, signed: lumi_update::Signed::NotChecked }, window, cx);
}

fn show(fetched: lumi_update::github::GithubFetched, window: &mut Window, cx: &mut App) {
    use std::rc::Rc;

    use lumi_shell::update_card::{CardAction, UpdateCard};
    let release = fetched.release.clone();
    let version = release.version.to_string();
    // 릴리스 노트: 정화한 Markdown 을 읽기 전용 보기로(웹뷰 없음) — 공용 새 버전 카드(lumi_shell::update_card)
    let notes_md = lumi_update::github::sanitize_notes(&release.body, lumi_update::github::NOTES_MAX_CHARS);
    let installable = crate::update_install::can_install(&fetched);
    let unsigned = !matches!(fetched.signed, lumi_update::Signed::Verified(_));
    let page = release.html_url.clone().filter(|u| u.starts_with("https://"));
    // 업데이트 안내 주소(네트워크에서 온 값)도 같은 관문으로(docs/93 재점검 5)
    let open_page = |url: String| -> CardAction { Rc::new(move |_, cx: &mut App| {
        crate::safe_open::open_url(&url, cx);
    }) };
    let (update, primary_id) = if installable {
        let f = fetched.clone();
        let act: CardAction = Rc::new(move |window, cx| crate::update_install::start(f.clone(), window, cx));
        (Some(act), "update-install")
    } else {
        (page.clone().map(open_page), "update-open")
    };
    let skip: CardAction = {
        let v = version.clone();
        Rc::new(move |_, cx| {
            let v = v.clone();
            update_ext(cx, move |e| e.update.skip_version = v.clone());
        })
    };
    let card = UpdateCard {
        current: env!("CARGO_PKG_VERSION").into(),
        new: version.into(),
        notes_md: (!notes_md.trim().is_empty()).then_some(notes_md),
        full_notes: page.filter(|_| installable).map(open_page),
        update,
        primary_id,
        notes_above: if unsigned { vec![(t!("updl-unsigned_hint").into(), false)] } else { Vec::new() },
        skip: Some(skip),
    };
    lumi_shell::update_card::open(card, window, cx);
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn newer_respects_skip() {
        assert!(is_newer("0.1.0", "0.2.0", ""));
        assert!(!is_newer("0.2.0", "0.2.0", ""));
        assert!(!is_newer("0.3.0", "0.2.0", ""));
        assert!(!is_newer("0.1.0", "0.2.0", "0.2.0"), "건너뛴 판");
        assert!(!is_newer("x", "0.2.0", ""));
    }

    #[test]
    fn builtin_keys_are_valid_and_user_keys_only_add() {
        let builtin = DEFAULT_PUBLIC_KEYS;
        assert!(!builtin.is_empty() && builtin.iter().all(|k| lumi_update::PublicKey::parse(k).is_ok()));
        assert_eq!(lumi_update::PublicKey::parse(builtin[0]).unwrap().key_id(), "3cc543ec25b3b46e");
        assert_eq!(effective_public_keys(builtin, "").as_deref(), Some(builtin[0]), "비우면 내장 키만");
        let other = "GDY27xJeDzpVnktr5ltoBjoEZB/YvwTIVhiRtV+p6tQ=";
        assert_eq!(effective_public_keys(builtin, other), Some(format!("{} {other}", builtin[0])), "사용자 키는 더해진다");
        assert_eq!(effective_public_keys(builtin, builtin[0]).as_deref(), Some(builtin[0]), "같은 키는 한 번");
        assert_eq!(effective_public_keys(builtin, "nope").as_deref(), Some(builtin[0]), "틀린 조각은 버리고 내장 키는 남는다");
        assert_eq!(effective_public_keys(&[], ""), None);
        assert!(lumi_update::github::validate_repo(DEFAULT_GITHUB_REPO).is_ok());
        // 시험은 기본 저장소로 나가지 않는다
        assert_eq!(effective_repo(""), "");
        assert_eq!(effective_repo(" o/r "), "o/r");
    }
}
