//! 묶음 I: 관리 화면 — 단축키 설정 창, 서식 관리 창, 설정 「편집기」 쪽 값.
//! `features.rs` 가 여기 세 함수(`register`·`register_handlers`·`catalogs`)를 한 줄씩 부른다.

pub(crate) mod editor_keys;
pub(crate) mod editor_prefs;
pub(crate) mod keymap_presets;
pub(crate) mod keymap_ui;
pub(crate) mod licenses;
pub(crate) mod selection_cmds;
pub(crate) mod template_manager;

use gpui_kit::App;
use gpui_kit::assets::IconName as Lucide;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

gpui_kit::actions!(md_manage, [OpenKeymapSettings, OpenKeymapPresets, ManageTemplates, OpenLicenses, OpenTerms]);

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    crate::ext::ext_menus::ensure(reg)?;
    reg.register(ActionSpec::new("tools.keymap", OpenKeymapSettings).icon(Lucide::Keyboard).menu(crate::ext::ext_menus::TOOLS, 105))?;
    reg.register(ActionSpec::new("tools.keymap_presets", OpenKeymapPresets).menu(crate::ext::ext_menus::TOOLS, 106))?;
    editor_keys::register(reg)?;
    selection_cmds::register(reg)?;
    // 템플릿 매니저는 「파일 > 템플릿으로 새 문서...」 창에 합쳤다(2026-11-14) — 메뉴에는 없고, 옛 명령 ID 는 같은 창을 연다
    reg.register(ActionSpec::new("file.manage_templates", ManageTemplates).icon(Lucide::LayoutTemplate))?;
    // 오픈소스 라이선스·이용약관: 프로그램 정보 창의 링크가 부른다(메뉴에는 두지 않는다, 2026-11-13 사용자: 두 창을 하나로 —
    // 문서는 별도 HTML 로 연다)
    reg.register(ActionSpec::new("help.licenses", OpenLicenses).icon(Lucide::Scale))?;
    reg.register(ActionSpec::new("help.terms", OpenTerms).icon(Lucide::FileText))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    // 도구 > 단축키 설정... = 설정 대화상자 「단축키」 쪽(2026-11-07, 독립 대화상자에서 옮김)
    cx.on_action(|_: &OpenKeymapSettings, cx| crate::with_window(cx, |w, cx| crate::ext::settings_ui::open_keymap(None, w, cx)));
    cx.on_action(|_: &OpenKeymapPresets, cx| crate::with_window(cx, keymap_presets::open));
    editor_keys::register_handlers(cx);
    selection_cmds::register_handlers(cx);
    cx.on_action(|_: &ManageTemplates, cx| crate::with_window(cx, |w, cx| template_manager::open(md_studio_manage::templates::Kind::Document, w, cx)));
    cx.on_action(|_: &OpenLicenses, cx| crate::with_window(cx, licenses::open));
    cx.on_action(|_: &OpenTerms, cx| licenses::open_terms(cx));
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    /// 앱 전체 레지스트리가 겹침 없이 서고(같은 ID·같은 문맥 같은 키면 오류) 묶음 I 명령이 메뉴에 있다.
    #[test]
    fn registers_into_full_registry() {
        let reg = crate::build_registry().expect("레지스트리");
        assert!(reg.get("file.manage_templates").is_some_and(|s| s.menu_placement().is_none()), "템플릿 매니저는 메뉴에 없다(새 문서 창에 합침)");
        // 오픈소스 라이선스·이용약관은 프로그램 정보 창의 링크다(메뉴에 없다, 2026-11-13)
        for id in ["help.licenses", "help.terms"] {
            assert!(reg.get(id).is_some_and(|s| s.menu_placement().is_none()), "{id}");
        }
        // 단축키 설정은 설정 대화상자의 쪽이라 도구 메뉴에서 뺐다(2026-11-08) — 명령은 팔레트로 남는다
        assert!(reg.get("tools.keymap").is_some_and(|s| s.menu_placement().is_none()));
    }
}
