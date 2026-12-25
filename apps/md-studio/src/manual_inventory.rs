//! 설명서 대조 자료(원본 `LumiMD.ManualInventory` + `--dump-ui`): 메뉴·명령·단축키·설정 칸·대화상자를 한 번에 낸다.
//!
//! - `MDStudio --dump-ui <폴더>` 는 창을 띄우지 않고 `ui.json`(기계용)·`manual-coverage.md`(사람용 대조표)를 쓰고 끝낸다.
//!   원본처럼 **언어는 한국어로 못박는다**(설명서 빌드가 부르는 길 하나, 따로 인자를 두지 않는다).
//! - 메뉴 항목마다 「설명서에 나오는가」를 본다: 그 언어의 사용 설명서 쪽(`help::PAGES_*`) 어딘가에 메뉴 이름(접근 키 표시 `&`·
//!   `...` 뗀 것) 또는 명령 ID 가 있으면 있음. 설정 칸은 키 이름(`[섹션]`·`키`)이 나오는가로 본다 — 설정 창 칸 이름은
//!   그리는 코드 안에 있어 창 없이 읽을 길이 없다(원본은 설정 스키마가 따로 있었다).
//! - 대화상자 목록은 F1 문맥(`help::DIALOG_PAGES`)이다 — 대화상자마다 설명서 쪽이 정해져 있다(원본은 손으로 적은 목록).
//! - 단축키는 메뉴 대조가 센다(설정 칸으로 또 세지 않는다, 원본 규칙).
//! - 시험(`ui_tests`)이 이 대조를 돌려 설명서 대조율이 떨어지지 않게 막는다.

use lumi_shell::ActionRegistry;
use lumi_shell::registry::Translate;
use serde::Serialize;

/// 메뉴 항목 하나.
#[derive(Serialize, Clone, Debug)]
pub(crate) struct MenuEntry {
    pub id: String,
    /// 메뉴 경로(화면 이름, `파일 > 내보내기`).
    pub menu: String,
    pub caption: String,
    /// 기본 단축키(화면 표시).
    pub keys: Vec<String>,
    /// 키 문맥(편집기 안 등)이 붙은 기본 단축키(화면 표시) — 설명서 단축키 표기 시험이 본다. 덤프에는 싣지 않는다.
    #[serde(skip)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub context_keys: Vec<String>,
    pub in_manual: bool,
}

/// 설정 칸 하나(설정 파일 키).
#[derive(Serialize, Clone, Debug)]
pub(crate) struct SettingEntry {
    /// `섹션.키`(맨 위 키는 섹션 없이).
    pub key: String,
    /// 기본값(JSON 글).
    pub default: String,
    pub in_manual: bool,
}

/// 대화상자(F1 문맥 → 설명서 쪽).
#[derive(Serialize, Clone, Debug)]
pub(crate) struct DialogEntry {
    pub help: String,
    pub page: String,
}

#[derive(Serialize, Clone, Debug)]
pub(crate) struct Inventory {
    pub locale: String,
    pub pages: Vec<String>,
    pub menus: Vec<MenuEntry>,
    pub settings: Vec<SettingEntry>,
    pub dialogs: Vec<DialogEntry>,
}

impl Inventory {
    /// (설명서에 나온 메뉴 수, 메뉴 수).
    pub fn menu_coverage(&self) -> (usize, usize) {
        (self.menus.iter().filter(|m| m.in_manual).count(), self.menus.len())
    }
    /// (설명서에 나온 설정 수, 설정 수).
    pub fn setting_coverage(&self) -> (usize, usize) {
        (self.settings.iter().filter(|s| s.in_manual).count(), self.settings.len())
    }
}

/// 메뉴 이름에서 접근 키 표시와 끝 `...`·`…` 를 뗀다.
fn plain(caption: &str) -> String {
    let mut s = caption.replace('&', "").trim().trim_end_matches("...").trim_end_matches('…').trim().to_string();
    // `(&X)` 꼴 접근 키 꼬리(한국어 메뉴)
    if let Some(i) = s.rfind('(')
        && s.ends_with(')')
        && s[i..].chars().count() == 3
    {
        s.truncate(i);
    }
    s.trim().to_string()
}

/// 설정 기본값을 `섹션.키` 목록으로 편다(표는 한 단계만 — 더 깊은 표는 한 칸으로).
fn flatten_settings(v: &serde_json::Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(map) = v.as_object() else { return out };
    for (k, val) in map {
        match val.as_object() {
            Some(inner) => {
                for (k2, v2) in inner {
                    out.push((format!("{k}.{k2}"), v2.to_string()));
                }
            }
            None => out.push((k.clone(), val.to_string())),
        }
    }
    out.sort();
    out
}

/// 명령 표·설정 기본값·설명서 쪽으로 대조 자료를 짓는다(창 없이). `tr` 은 그 언어의 문구.
pub(crate) fn build(reg: &ActionRegistry, tr: &dyn Translate, locale: &str, pages: &[(&str, &str)], settings_default: &serde_json::Value) -> Inventory {
    let manual: String = pages.iter().map(|(_, t)| *t).collect::<Vec<_>>().join("\n");
    let lower = manual.to_lowercase();
    let menu_name = |path: &str| -> String {
        let mut acc = String::new();
        let mut names = Vec::new();
        for seg in path.split('/') {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(seg);
            names.push(plain(&reg.menu_title(&acc, tr)));
        }
        names.join(" > ")
    };
    let mut menus = Vec::new();
    for spec in reg.specs() {
        let Some(place) = spec.menu_placement() else { continue };
        let id = spec.id().to_string();
        let caption = plain(&reg.menu_item_title(&id, tr));
        let in_manual = (!caption.is_empty() && manual.contains(&caption)) || manual.contains(&id);
        let keys = spec.keys().iter().filter(|k| k.context.is_none()).map(|k| lumi_shell::keymap::display(&k.keystrokes)).collect();
        let context_keys = spec.keys().iter().filter(|k| k.context.is_some()).map(|k| lumi_shell::keymap::display(&k.keystrokes)).collect();
        menus.push(MenuEntry { id, menu: menu_name(&place.path), caption, keys, context_keys, in_manual });
    }
    menus.sort_by(|a, b| a.menu.cmp(&b.menu).then(a.id.cmp(&b.id)));
    let settings = flatten_settings(settings_default)
        .into_iter()
        .map(|(key, default)| {
            let (sec, name) = key.split_once('.').unwrap_or(("", key.as_str()));
            let in_manual = lower.contains(&format!("[{}]", sec.to_lowercase())) && lower.contains(&name.to_lowercase()) || lower.contains(&key.to_lowercase());
            SettingEntry { key, default, in_manual }
        })
        .collect();
    let dialogs = crate::ext::help::DIALOG_PAGES.iter().map(|(h, p)| DialogEntry { help: h.to_string(), page: p.to_string() }).collect();
    Inventory { locale: locale.to_string(), pages: pages.iter().map(|(n, _)| n.to_string()).collect(), menus, settings, dialogs }
}

/// 사람용 대조표(Markdown).
pub(crate) fn to_markdown(inv: &Inventory) -> String {
    let yes = |b: bool| if b { "○" } else { "—" };
    let esc = |s: &str| s.replace('|', "\\|");
    let (mh, mt) = inv.menu_coverage();
    let (sh, st) = inv.setting_coverage();
    let mut out = String::new();
    out.push_str("# MDStudio 설명서 대조표\n\n");
    out.push_str(&format!("`MDStudio --dump-ui` 가 만든 표다(언어 {}). 쪽 {}개.\n\n", inv.locale, inv.pages.len()));
    out.push_str(&format!("- 메뉴 명령: 설명서에 나옴 {mh} / {mt}\n- 설정 칸: 설명서에 나옴 {sh} / {st}\n- 대화상자: {}\n\n", inv.dialogs.len()));
    out.push_str("## 메뉴·명령·단축키\n\n| 메뉴 | 이름 | 명령 ID | 단축키 | 설명서 |\n|---|---|---|---|---|\n");
    for m in &inv.menus {
        out.push_str(&format!("| {} | {} | `{}` | {} | {} |\n", esc(&m.menu), esc(&m.caption), m.id, esc(&m.keys.join(", ")), yes(m.in_manual)));
    }
    out.push_str("\n## 설정 칸(설정 파일 키)\n\n| 키 | 기본값 | 설명서 |\n|---|---|---|\n");
    for s in &inv.settings {
        let d: String = s.default.chars().take(40).collect();
        out.push_str(&format!("| `{}` | `{}` | {} |\n", s.key, esc(&d), yes(s.in_manual)));
    }
    out.push_str("\n## 대화상자(F1 문맥 → 설명서 쪽)\n\n| F1 문맥 | 쪽 |\n|---|---|\n");
    for d in &inv.dialogs {
        out.push_str(&format!("| `{}` | {} |\n", d.help, d.page));
    }
    out
}

/// `--dump-ui <폴더>` 를 받았으면 쓰고 종료 코드를, 아니면 `None`.
pub(crate) fn run_if_requested() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = args.iter().position(|a| {
        let t = a.trim().trim_start_matches(['-', '/']).to_ascii_lowercase();
        t == "dump-ui"
    })?;
    let dir = args.get(at + 1).map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("ui-dump"));
    Some(match dump(&dir) {
        Ok(()) => {
            println!("{}", dir.display());
            0
        }
        Err(e) => {
            eprintln!("--dump-ui: {e}");
            1
        }
    })
}

fn dump(dir: &std::path::Path) -> Result<(), String> {
    let i18n = lumi_i18n::I18n::new("ko");
    for (l, n, t) in lumi_shell::SHELL_CATALOGS.iter().copied().chain(crate::app_catalogs()) {
        i18n.add_ftl(l, n, t).map_err(|e| e.to_string())?;
    }
    let reg = crate::build_registry().map_err(|e| e.to_string())?;
    let defaults = serde_json::to_value(crate::Prefs::default()).map_err(|e| e.to_string())?;
    let inv = build(&reg, &i18n, "ko", crate::ext::help::pages_for("ko"), &defaults);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&inv).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("ui.json"), json).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("manual-coverage.md"), to_markdown(&inv)).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn plain_drops_access_keys_and_ellipsis() {
        assert_eq!(plain("&Open..."), "Open");
        assert_eq!(plain("열기(&O)..."), "열기");
        assert_eq!(plain("내보내기…"), "내보내기");
    }

    #[test]
    fn settings_flatten_one_level() {
        let v = serde_json::json!({ "a": 1, "doc": { "tab": 4, "x": { "y": 1 } } });
        assert_eq!(flatten_settings(&v), vec![("a".into(), "1".into()), ("doc.tab".into(), "4".into()), ("doc.x".into(), "{\"y\":1}".into())]);
    }
}
