//! 단축키 재정의 파일(설정 폴더 `keymap.toml`, SQLStudio 와 같은 꼴 `[bindings]` 명령 ID = [키, …]).
//! 재정의 엔진은 셸(`lumi_shell::keymap`): 시작할 때 읽어 검사(`sanitize`: 모르는 ID·잘못된 키·예약 키는 빼고 로그)한 뒤 적용한다.
//! 원본 `LumiMD.Shortcuts`의 단축키 설정 창은 아직 옮기지 않았다 — 도구 > 단축키 파일 열기로 파일을 고치고
//! 명령 팔레트(Ctrl+K)의 「단축키 다시 불러오기」로 건다.

use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::keymap::{self as km, KeymapOverrides};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

gpui_kit::actions!(md_keymap, [OpenKeymapFile, ReloadKeymap]);

pub(crate) const FILE_NAME: &str = "keymap.toml";

const HEADER: &str = "# MDStudio 단축키 재정의 / shortcut overrides.\n\
# 명령 ID = [키, ...]. 키는 GPUI 표기(ctrl-alt-k), 빈 목록 = 키 없음. 예: \"format.bold\" = [\"ctrl-shift-b\"]\n\
# 고친 뒤 명령 팔레트(Ctrl+K)의 「단축키 다시 불러오기」. 예약 키(글자·Enter·Esc·Ctrl+C/V/X/Z/Y/A·Alt+메뉴 글자 등)는 빠집니다.\n\n";

pub(crate) fn path(cx: &App) -> PathBuf {
    crate::ext::ext_prefs::config_dir(cx).join(FILE_NAME)
}

/// 파일을 읽는다. 없으면 빈 재정의, 읽을 수 없으면 `Err(이유)`.
pub(crate) fn read_file(path: &Path) -> Result<KeymapOverrides, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml_edit::de::from_str(&text).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(KeymapOverrides::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// 읽어서 검사해 적용한다. 돌려주는 값: (적용한 명령 수, 뺀 항목 설명들) 또는 읽기 오류.
pub(crate) fn load_and_apply(cx: &mut App) -> Result<(usize, Vec<String>), String> {
    let ov = read_file(&path(cx))?;
    let menu_keys = km::menu_access_keys(cx);
    let (clean, dropped) = km::sanitize(ActionRegistry::global(cx), &ov, &menu_keys);
    for d in &dropped {
        log::warn!("단축키 재정의 뺌: {d}");
    }
    let n = clean.bindings.len();
    km::apply_overrides(cx, clean);
    Ok((n, dropped))
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    crate::ext::ext_menus::ensure(reg)?;
    reg.register(ActionSpec::new("tools.keymap_file", OpenKeymapFile).icon(gpui_kit::assets::IconName::Keyboard).menu(crate::ext::ext_menus::TOOLS, 110))?;
    reg.register(ActionSpec::new("tools.keymap_reload", ReloadKeymap).menu(crate::ext::ext_menus::TOOLS, 120))
}

pub(crate) fn register_handlers(cx: &mut App) {
    if let Err(e) = load_and_apply(cx) {
        log::warn!("keymap.toml 을 읽지 못함: {e}");
    }
    cx.on_action(|_: &OpenKeymapFile, cx| {
        crate::with_window(cx, |window, cx| {
            let p = path(cx);
            if !p.exists() {
                let _ = p.parent().map(std::fs::create_dir_all);
                if let Err(e) = std::fs::write(&p, format!("{HEADER}[bindings]\n")) {
                    window.push_notification(Notification::error(t!("keymap.write_error", error = e.to_string())), cx);
                    return;
                }
            }
            if let Some(area) = crate::area::AreaHandle::get(cx) {
                area.update(cx, |a, cx| a.open_paths(vec![p], window, cx));
            }
        })
    });
    cx.on_action(|_: &ReloadKeymap, cx| {
        let result = load_and_apply(cx);
        crate::with_window(cx, move |window, cx| match result {
            Ok((n, dropped)) => {
                window.push_notification(Notification::success(t!("keymap.reloaded", count = n as i64)), cx);
                if !dropped.is_empty() {
                    window.push_notification(Notification::warning(t!("keymap.dropped", items = dropped.join(", "))), cx);
                }
            }
            Err(e) => window.push_notification(Notification::error(t!("keymap.read_error", error = e)), cx),
        });
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn missing_file_is_empty_and_broken_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(FILE_NAME);
        assert!(read_file(&p).unwrap().is_empty());
        std::fs::write(&p, format!("{HEADER}[bindings]\n\"format.bold\" = [\"ctrl-shift-b\"]\n")).unwrap();
        assert_eq!(read_file(&p).unwrap().get("format.bold"), Some(&vec!["ctrl-shift-b".to_string()]));
        std::fs::write(&p, "[bindings\n").unwrap();
        assert!(read_file(&p).is_err());
    }
}
