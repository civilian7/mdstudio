//! macOS 앱 메뉴(메뉴 막대 맨 앞, 앱 이름으로 보이는 메뉴).
//!
//! macOS 는 메뉴 막대의 **첫 메뉴를 앱 메뉴로 쓰고 제목을 프로세스 이름으로 바꾼다**. 앱 메뉴를 따로 두지 않으면
//! 「파일」이 그 자리에 들어가 제목이 영문 앱 이름(MDStudio …)이 되고 「파일」 메뉴는 보이지 않는다(2026-11-26 맥 확인).
//! 그래서 맥에서만 맨 앞에 앱 메뉴를 넣고 macOS 관례대로 정보·설정·종료를 그리로 옮긴다
//! (다른 메뉴에서는 뺀다 — [`MOVED_TO_APP_MENU`]). 문구는 셸 카탈로그(`shell-macos-*`)라 고른 언어를 따른다.

use gpui_kit::{App, Menu, MenuItem, SystemMenuType};
use lumi_i18n::FluentArgs;

use crate::actions::{HideApp, HideOtherApps, ShowAllApps};
use crate::registry::ActionRegistry;

/// 맥에서 앱 메뉴로 옮기고 다른 메뉴에서는 빼는 표준 명령.
pub const MOVED_TO_APP_MENU: [&str; 3] = ["app.about", "app.settings", "app.quit"];

/// 앱 메뉴를 만든다(맥이 아니어도 만들 수 있다 — 시험용).
pub fn app_menu(cx: &App) -> Menu {
    let app_name = cx.global::<crate::ShellRuntime>().config.app_name.to_string();
    let i18n = lumi_i18n::global();
    let with_app = |key: &str| {
        let mut args = FluentArgs::new();
        args.set("app", app_name.clone());
        i18n.tr_args(key, &args)
    };
    let reg = ActionRegistry::global(cx);
    let registered = |id: &str, name: String| {
        reg.get(id).filter(|spec| spec.is_menu_visible(cx)).map(|spec| MenuItem::Action {
            name: name.into(),
            action: spec.action().boxed_clone(),
            os_action: None,
            checked: false,
            disabled: !spec.is_enabled(cx),
        })
    };

    let mut items = Vec::new();
    let group = |items: &mut Vec<MenuItem>, add: Vec<MenuItem>| {
        if add.is_empty() {
            return;
        }
        if !items.is_empty() {
            items.push(MenuItem::Separator);
        }
        items.extend(add);
    };
    group(&mut items, registered("app.about", with_app("shell-macos-about")).into_iter().collect());
    group(&mut items, registered("app.settings", reg.menu_item_title("app.settings", i18n)).into_iter().collect());
    group(&mut items, vec![MenuItem::os_submenu(i18n.tr("shell-macos-services"), SystemMenuType::Services)]);
    group(
        &mut items,
        vec![
            MenuItem::action(with_app("shell-macos-hide"), HideApp),
            MenuItem::action(i18n.tr("shell-macos-hide_others"), HideOtherApps),
            MenuItem::action(i18n.tr("shell-macos-show_all"), ShowAllApps),
        ],
    );
    group(&mut items, registered("app.quit", with_app("shell-macos-quit")).into_iter().collect());
    Menu { name: app_name.into(), items, disabled: false }
}

/// 레지스트리로 만든 메뉴 막대를 맥 배치로 바꾼다: [`MOVED_TO_APP_MENU`] 항목을 빼고(남는 구분선·빈 메뉴도 정리)
/// 맨 앞에 [`app_menu`]를 넣는다.
pub fn arrange(menus: Vec<Menu>, cx: &App) -> Vec<Menu> {
    let reg = ActionRegistry::global(cx);
    let moved: Vec<_> = MOVED_TO_APP_MENU.iter().filter_map(|id| reg.get(id)).map(|spec| spec.action().boxed_clone()).collect();
    let mut out = vec![app_menu(cx)];
    out.extend(menus.into_iter().filter_map(|menu| strip(menu, &moved)));
    out
}

fn strip(menu: Menu, moved: &[Box<dyn gpui_kit::Action>]) -> Option<Menu> {
    let mut items: Vec<MenuItem> = Vec::new();
    for item in menu.items {
        match item {
            MenuItem::Action { ref action, .. } if moved.iter().any(|m| m.partial_eq(action.as_ref())) => {}
            MenuItem::Submenu(sub) => items.extend(strip(sub, moved).map(MenuItem::Submenu)),
            MenuItem::Separator if items.is_empty() || matches!(items.last(), Some(MenuItem::Separator)) => {}
            other => items.push(other),
        }
    }
    while matches!(items.last(), Some(MenuItem::Separator)) {
        items.pop();
    }
    (!items.is_empty()).then_some(Menu { items, ..menu })
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use gpui_kit::{Menu, MenuItem};
    use serde::{Deserialize, Serialize};

    use crate::prefs::{HasShellPrefs, ShellPrefs};
    use crate::{ActionRegistry, ShellConfig};

    #[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
    #[serde(default)]
    struct MacPrefs {
        #[serde(flatten)]
        shell: ShellPrefs,
    }

    impl lumi_settings::Settings for MacPrefs {
        const APP_ID: &'static str = "lumi-shell-mac-menu-test";
        const SCHEMA_VERSION: u32 = 1;
    }

    impl HasShellPrefs for MacPrefs {
        fn shell(&self) -> &ShellPrefs {
            &self.shell
        }
        fn shell_mut(&mut self) -> &mut ShellPrefs {
            &mut self.shell
        }
    }

    fn names(menu: &Menu) -> Vec<String> {
        menu.items
            .iter()
            .map(|i| match i {
                MenuItem::Action { name, .. } => name.to_string(),
                MenuItem::Separator => "-".into(),
                MenuItem::Submenu(m) => format!("{} >", m.name),
                MenuItem::SystemMenu(m) => format!("{} (system)", m.name),
            })
            .collect()
    }

    /// 맥 배치: 맨 앞에 앱 메뉴(고른 언어 문구), 정보·설정·종료는 앱 메뉴에만, 남는 구분선 없음.
    #[gpui::test]
    fn app_menu_comes_first_in_the_chosen_language(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("lumi-shell-mac-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (store, _) = lumi_settings::SettingsStore::<MacPrefs>::open_at(&dir);
        cx.update(|cx| {
            gpui_kit::init(cx);
            let mut reg = ActionRegistry::new();
            crate::register_standard(&mut reg).unwrap();
            crate::init(cx, ShellConfig::new("MacTest", "0.0.0"), reg, Box::new(store)).unwrap();
        });
        for (locale, expect) in [
            ("ko", ["MacTest에 관하여", "-", "설정...", "-", "서비스 (system)", "-", "MacTest 가리기", "기타 가리기", "모두 보기", "-", "MacTest 종료"]),
            ("en", ["About MacTest", "-", "Settings...", "-", "Services (system)", "-", "Hide MacTest", "Hide Others", "Show All", "-", "Quit MacTest"]),
        ] {
            lumi_i18n::set_thread_locale(Some(locale));
            let menus = cx.update(|cx| {
                let reg = ActionRegistry::global(cx);
                let built = reg.build_menus(lumi_i18n::global(), &|_| false);
                super::arrange(built, cx)
            });
            assert_eq!(menus[0].name.as_ref(), "MacTest");
            assert_eq!(names(&menus[0]), expect, "{locale}");
            let file = &menus[1];
            let file_items = names(file);
            assert!(!file_items.iter().any(|n| n.contains("종료") || n.contains("Exit") || n.starts_with("설정") || n.starts_with("Settings")), "{locale}: {file_items:?}");
            for m in &menus[1..] {
                let n = names(m);
                assert!(n.first().is_none_or(|f| f != "-") && n.last().is_none_or(|l| l != "-"), "{locale}: {} {n:?}", m.name);
                assert!(!n.iter().any(|x| x.contains("프로그램 정보") || x.starts_with("About")), "{locale}: {} {n:?}", m.name);
            }
        }
        lumi_i18n::set_thread_locale(None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
