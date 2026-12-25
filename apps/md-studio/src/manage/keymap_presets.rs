//! 편집기 단축키 배치(7차 C, 원본 `SourceConfig` 「글쇠 배치」 = `SCEditorKeymapApply` + `COMPONENT\TextEditor\Keymaps\*.json`).
//!
//! - 배치는 원본 JSON 넷(기본·Visual Studio·Borland·JetBrains)을 MDStudio 명령 ID 로 옮긴 데이터 파일 `resources/keymaps/*.toml`
//!   (옮기지 못한 항목은 파일 끝 주석에 까닭). 원본처럼 **기본과 다른 것만** 적는다. 「기본」은 다른 배치가 건드리는 명령을 모두
//!   기본 키로 되돌리는 배치로 만든다(원본 `ResetDefaults` 와 같은 뜻).
//! - 고르면 **적용 전 미리 보기**(SQLStudio 단축키 프리셋과 같은 셸 검증기 `lumi_shell::keymap::preset::preview`): 바뀌는 명령(전 → 후,
//!   사용자 재정의를 덮으면 ●, 키를 빼앗겨 바뀐 명령 ↳), 거부된 항목과 까닭(예약 키·없는 명령·같은 배치 안 겹침). 원본은 겹침을
//!   로그에만 적었다(`MdLogKeymapClashes`) — 여기서는 화면에 낸다.
//! - **OS 별 키(2026-11-26, docs/104 3.1절)**: 배치 파일의 `[bindings]` 는 원본(IDE 의 Windows 배치)의 `ctrl-` 표기 그대로 Windows·Linux 표다.
//!   맥에서는 [`parse_preset`] 이 `[preset] mac_ctrl`·`mac_skip` 과 `[macos]` 표로 맥 키 표를 만든다(형식은 각 파일 머리 주석).
//!   번역은 순수 함수라 어느 OS 에서 돌려도 두 표를 시험할 수 있다.
//! - [적용]은 단축키 설정과 같은 `keymap.toml` 에 기본과의 차이만 쓰고 바로 건다. [되돌리기]는 적용 전으로.
//! - (8차 F) 적용한 배치 **이름**을 `[editor] keymap_preset` 에 남긴다(원본 `EditorKeymap`): 창 위 「지금 배치」 줄(그 뒤 키를 손봤으면
//!   「바꾼 키 있음」), 다음에 열 때 그 배치가 골라져 있고, 단축키 설정 창 단추에도 이름. [되돌리기]는 이름도 되돌린다.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _,
    button::Button,
    radio::{Radio, RadioGroup},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::ActionRegistry;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use lumi_shell::keymap::preset::{self, KeymapPreset, PresetPreview, Rejection};
use lumi_shell::keymap::{self as km, KeymapOverrides};

/// 맥에서 `[bindings]` 의 한 타짜리 `ctrl-` 키를 어떻게 옮기나(`[preset] mac_ctrl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MacCtrl {
    /// 그대로 Ctrl(맥 Control). 안 적으면 이것 — 내 배치(사용자 파일)가 예전과 같게 동작한다.
    #[default]
    Ctrl,
    /// 한 타짜리 `ctrl-` → `cmd-`(⌘). 두 타 이상 조합(`ctrl-k ctrl-c`)은 첫 타 ⌘K 가 명령 찾기와 겹쳐 Ctrl 그대로 둔다.
    Secondary,
}

/// 배치 파일에서 맥 쪽 필드만(공용 `KeymapPreset` 이 모르는 부분).
#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct MacFields {
    preset: MacPresetFields,
    /// 명령 ID → 맥 키 목록(그 명령은 번역하지 않고 이 목록으로 바꾼다, `[]` = 키 없음).
    macos: BTreeMap<String, Vec<String>>,
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct MacPresetFields {
    mac_ctrl: MacCtrl,
    /// 맥에서는 이 명령을 배치에서 뺀다(기본 키 그대로 — 맥 예약 키·맥 IDE 에 대응이 없는 키).
    mac_skip: Vec<String>,
}

/// 한 타(`ctrl-shift-z`)의 `ctrl-` 을 `cmd-` 로. Ctrl 이 없으면 그대로.
fn stroke_ctrl_to_cmd(stroke: &str) -> String {
    const MODS: [&str; 11] = ["ctrl", "control", "alt", "option", "shift", "cmd", "secondary", "win", "super", "platform", "fn"];
    let mut rest = stroke;
    let mut mods: Vec<&str> = Vec::new();
    let mut had_ctrl = false;
    while let Some((m, r)) = rest.split_once('-') {
        if r.is_empty() || !MODS.contains(&m) {
            break;
        }
        if m == "ctrl" || m == "control" {
            had_ctrl = true;
            mods.push("cmd");
        } else {
            mods.push(m);
        }
        rest = r;
    }
    if had_ctrl { format!("{}-{rest}", mods.join("-")) } else { stroke.to_string() }
}

/// 맥 키 번역(순수 함수): `Secondary` 이고 한 타짜리면 `ctrl-` → `cmd-`, 아니면 그대로.
pub(crate) fn translate_for_mac(key: &str, how: MacCtrl) -> String {
    if how == MacCtrl::Ctrl || key.split_whitespace().count() != 1 { key.to_string() } else { stroke_ctrl_to_cmd(key.trim()) }
}

/// 배치 파일 글을 읽는다. `mac` 이면 맥 키 표로 풀어 `bindings` 에 담는다(어느 OS 에서 돌려도 같다).
pub(crate) fn parse_preset(text: &str, mac: bool) -> Result<KeymapPreset, toml_edit::de::Error> {
    let mut p = toml_edit::de::from_str::<KeymapPreset>(text)?;
    if mac {
        let m = toml_edit::de::from_str::<MacFields>(text)?;
        let how = m.preset.mac_ctrl;
        let mut b: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, keys) in &p.bindings {
            if m.preset.mac_skip.contains(id) {
                continue;
            }
            b.insert(id.clone(), keys.iter().map(|k| translate_for_mac(k, how)).collect());
        }
        b.extend(m.macos);
        p.bindings = b;
        p.keep_keys = p.keep_keys.iter().map(|k| translate_for_mac(k, how)).collect();
    }
    Ok(p)
}

/// 원본 배치를 옮긴 파일(앱에 넣어 둔다). 첫째는 「기본」(이름표뿐 — 바인딩은 실행 때 만든다).
pub(crate) const PRESET_FILES: [(&str, &str); 5] = [
    ("default", include_str!("../../resources/keymaps/default.toml")),
    ("visualstudio", include_str!("../../resources/keymaps/visualstudio.toml")),
    ("borland", include_str!("../../resources/keymaps/borland.toml")),
    ("jetbrains", include_str!("../../resources/keymaps/jetbrains.toml")),
    ("vscode", include_str!("../../resources/keymaps/vscode.toml")),
];

/// 배치를 읽는다: 앱에 든 넷 + 내 배치(설정 폴더 `keymaps/*.toml` — 자료 묶음이 풀어 둔 것, 앱에 든 id 와 같으면 뺀다).
/// 「기본」은 다른 배치가 정한 명령마다 레지스트리 기본 키를 넣는다.
pub(crate) fn presets(cx: &App) -> Vec<KeymapPreset> {
    presets_with(ActionRegistry::global(cx), user_presets(&crate::ext::data_pack::dirs(cx).keymaps))
}

/// 내 배치 폴더의 `*.toml`(이름 차례, 읽지 못한 것은 로그만).
pub(crate) fn user_presets(dir: &std::path::Path) -> Vec<KeymapPreset> {
    user_presets_for(dir, cfg!(target_os = "macos"))
}

/// [`user_presets`] 를 OS 를 골라(시험용).
pub(crate) fn user_presets_for(dir: &std::path::Path, mac: bool) -> Vec<KeymapPreset> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml"))).collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            parse_preset(&text, mac).map_err(|e| log::warn!("단축키 배치 {} 읽기 실패: {e}", p.display())).ok()
        })
        .filter(|p| !p.preset.id.is_empty() && !PRESET_FILES.iter().any(|(id, _)| *id == p.preset.id))
        .collect()
}

/// 앱에 든 배치 + `extra`(내 배치).
pub(crate) fn presets_with(reg: &ActionRegistry, extra: Vec<KeymapPreset>) -> Vec<KeymapPreset> {
    presets_with_os(reg, extra, cfg!(target_os = "macos"))
}

/// [`presets_with`] 를 OS 를 골라(시험용). `extra` 는 같은 OS 로 읽은 것이어야 한다.
pub(crate) fn presets_with_os(reg: &ActionRegistry, extra: Vec<KeymapPreset>, mac: bool) -> Vec<KeymapPreset> {
    let mut all: Vec<KeymapPreset> = PRESET_FILES
        .iter()
        .filter_map(|(name, text)| parse_preset(text, mac).map_err(|e| log::warn!("단축키 배치 {name} 읽기 실패: {e}")).ok())
        .collect();
    all.extend(extra);
    let ids: Vec<String> = all.iter().flat_map(|p| p.bindings.keys().cloned()).collect();
    if let Some(def) = all.iter_mut().find(|p| p.preset.id == "default") {
        let mut b = BTreeMap::new();
        for id in ids {
            if let Some(spec) = reg.get(&id) {
                b.insert(id, km::default_keystrokes(spec));
            }
        }
        def.bindings = b;
    }
    all
}

pub(crate) struct PresetDialog {
    presets: Vec<KeymapPreset>,
    picked: usize,
    preview: Option<Arc<PresetPreview>>,
    undo: Option<(KeymapOverrides, String)>,
    message: Option<(bool, String)>,
    focus: FocusHandle,
}

#[cfg(test)]
pub(crate) struct PresetDialogHandle(pub WeakEntity<PresetDialog>);
#[cfg(test)]
impl Global for PresetDialogHandle {}

pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let presets = presets(cx);
        let saved = super::editor_prefs::current(cx).keymap_preset;
        let picked = presets.iter().position(|p| p.preset.id == saved).unwrap_or(0);
        let mut d = PresetDialog { presets, picked, preview: None, undo: None, message: None, focus: cx.focus_handle() };
        d.refresh_preview(cx);
        d
    });
    #[cfg(test)]
    cx.set_global(PresetDialogHandle(view.downgrade()));
    let focus = view.read(cx).focus.clone();
    // Enter 로 적용하지 않는다(키 배치는 단추로만 바꾼다)
    dialog_kit::form_dialog("HelpKeymap", || t!("mdkm.preset.title").into())
        .width(DialogWidth::L)
        .initial_focus(focus)
        .enter_submits(false)
        .open(window, cx, move |d, _, _| d.child(view.clone()));
}

fn title_of(id: &str, cx: &App) -> String {
    let reg = ActionRegistry::global(cx);
    if reg.get(id).is_some() { reg.title(id, lumi_i18n::global()) } else { id.to_string() }
}

fn rejection_text(r: &Rejection, cx: &App) -> String {
    match r {
        Rejection::UnknownId => t!("mdkm.preset.reject.unknown"),
        Rejection::Invalid => t!("mdkm.preset.reject.invalid"),
        Rejection::Reserved(r) => super::keymap_ui::reserved_text(*r),
        Rejection::TakenBy(id) => t!("mdkm.preset.reject.taken", command = title_of(id, cx)),
        Rejection::Kept => t!("mdkm.preset.reject.invalid"),
    }
}

/// 배치 ID → 보이는 이름(없는 ID 는 None).
fn preset_title(presets: &[KeymapPreset], id: &str) -> Option<String> {
    let p = presets.iter().find(|p| p.preset.id == id)?;
    Some(if p.preset.id == "default" { t!("mdkm.preset.default") } else { p.preset.title.clone() })
}

/// 단축키 설정 창 단추·설정 쪽에 보일 「지금 배치」 이름. 고른 적이 없으면 None.
pub(crate) fn current_title(cx: &App) -> Option<String> {
    let id = super::editor_prefs::current(cx).keymap_preset;
    if id.is_empty() {
        return None;
    }
    preset_title(&presets(cx), &id)
}

/// 지금 키가 저장된 배치와 같은가(그 뒤 손본 키가 없나).
fn matches_saved(presets: &[KeymapPreset], cx: &App) -> Option<bool> {
    let id = super::editor_prefs::current(cx).keymap_preset;
    let p = presets.iter().find(|p| p.preset.id == id)?;
    Some(preset::preview(ActionRegistry::global(cx), &km::current_overrides(cx), p, &km::menu_access_keys(cx)).is_noop())
}

fn keys_label(keys: &[String]) -> String {
    if keys.is_empty() { t!("mdkm.preset.no_key") } else { keys.iter().map(|k| km::display(k)).collect::<Vec<_>>().join(", ") }
}

impl PresetDialog {
    fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.presets.get(self.picked) else { return };
        self.preview = Some(Arc::new(preset::preview(ActionRegistry::global(cx), &km::current_overrides(cx), p, &km::menu_access_keys(cx))));
        cx.notify();
    }

    pub(crate) fn pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.picked = ix.min(self.presets.len().saturating_sub(1));
        self.message = None;
        self.refresh_preview(cx);
    }

    /// [적용]: 미리 본 재정의를 쓰고 건다. 적용 전 재정의를 [되돌리기]용으로 둔다.
    pub(crate) fn apply(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.preview.clone().filter(|p| !p.is_noop()) else { return };
        let before = km::current_overrides(cx);
        let before_name = super::editor_prefs::current(cx).keymap_preset;
        let name = self.presets.get(self.picked).map(|p| p.preset.id.clone()).unwrap_or_default();
        match super::keymap_ui::save_and_apply(cx, p.result.clone()) {
            Ok(()) => {
                super::editor_prefs::update(cx, move |e| e.keymap_preset = name);
                self.undo = Some((before, before_name));
                self.message = Some((false, t!("mdkm.preset.applied", count = p.changes.len() as i64)));
                self.refresh_preview(cx);
            }
            Err(e) => self.message = Some((true, t!("mdkm.save_failed", error = e))),
        }
        cx.notify();
    }

    /// [되돌리기]: 적용 전 재정의로.
    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        let Some((before, name)) = self.undo.take() else { return };
        match super::keymap_ui::save_and_apply(cx, before) {
            Ok(()) => {
                super::editor_prefs::update(cx, move |e| e.keymap_preset = name);
                self.message = Some((false, t!("mdkm.preset.undone")));
            }
            Err(e) => self.message = Some((true, t!("mdkm.save_failed", error = e))),
        }
        self.refresh_preview(cx);
    }

    #[cfg(test)]
    pub(crate) fn preview_for_test(&self) -> Option<Arc<PresetPreview>> {
        self.preview.clone()
    }

    #[cfg(test)]
    pub(crate) fn picked_for_test(&self) -> usize {
        self.picked
    }

    #[cfg(test)]
    pub(crate) fn preset_ids_for_test(&self) -> Vec<String> {
        self.presets.iter().map(|p| p.preset.id.clone()).collect()
    }
}

impl Render for PresetDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger, warning) = (theme.muted_foreground, theme.danger, theme.warning);
        let row_h = lumi_theme::layout::row_h(cx);
        let mut group = RadioGroup::vertical("mdkp-presets");
        for (ix, p) in self.presets.iter().enumerate() {
            let title = if p.preset.id == "default" { t!("mdkm.preset.default") } else { p.preset.title.clone() };
            group = group.child(Radio::new(("mdkp-preset", ix)).label(title));
        }
        // 지금 배치(8차 F): 저장된 이름 + 그 뒤 손본 키가 있나
        let saved = super::editor_prefs::current(cx).keymap_preset;
        let now_line = match (preset_title(&self.presets, &saved), matches_saved(&self.presets, cx)) {
            (Some(name), Some(true)) => t!("mdkm.preset.current", name = name),
            (Some(name), _) => t!("mdkm.preset.current_modified", name = name),
            (None, _) => t!("mdkm.preset.current_none"),
        };
        let mut body = v_flex().track_focus(&self.focus).gap(dialog_kit::row_gap(cx)).child(div().id("mdkp-current").child(now_line)).child(dialog_kit::field_row_top(
            t!("mdkm.preset.field"),
            LabelWidth::Short,
            group.selected_index(Some(self.picked)).on_click(cx.listener(|d, ix: &usize, _, cx| d.pick(*ix, cx))),
            cx,
        ));
        if let Some(p) = &self.preview {
            let mut list = v_flex();
            if p.is_noop() {
                list = list.child(div().text_color(muted).child(t!("mdkm.preset.noop")));
            }
            for c in &p.changes {
                let mark = if c.displaced { "↳ " } else if c.was_user { "● " } else { "" };
                list = list.child(
                    div()
                        .min_h(row_h)
                        .when(c.displaced, |d| d.text_color(warning))
                        .child(format!("{mark}{} — {} → {}", title_of(&c.id, cx), keys_label(&c.before), keys_label(&c.after))),
                );
            }
            for r in &p.rejected {
                list = list.child(div().min_h(row_h).text_color(danger).child(t!(
                    "mdkm.preset.rejected",
                    command = title_of(&r.id, cx),
                    key = km::display(&r.key),
                    reason = rejection_text(&r.why, cx)
                )));
            }
            body = body
                .child(dialog_kit::hint_text(t!("mdkm.preset.summary", changes = p.changes.len() as i64, rejected = p.rejected.len() as i64), cx))
                .child(div().id("mdkp-preview").max_h(row_h * 14.).overflow_y_scrollbar().child(list))
                .when(p.changes.iter().any(|c| c.was_user), |v| v.child(dialog_kit::hint_text(t!("mdkm.preset.user_note"), cx)));
        }
        if let Some((bad, m)) = &self.message {
            body = body.child(if *bad { dialog_kit::error_text(m.clone(), cx) } else { dialog_kit::hint_text(m.clone(), cx) });
        }
        let can_apply = self.preview.as_ref().is_some_and(|p| !p.is_noop());
        let left = Button::new("mdkp-undo").outline().label(t!("mdkm.preset.undo")).disabled(self.undo.is_none()).on_click(cx.listener(|d, _, _, cx| d.undo(cx)));
        body.child(
            dialog_kit::button_row_with_left(left, cx)
                .ok(Button::new("mdkp-apply").label(t!("common.ok")).disabled(!can_apply).on_click(cx.listener(|d, _, _, cx| d.apply(cx))))
                .cancel(dialog_kit::cancel_button("mdkp-close")),
        )
    }
}

#[cfg(test)]
mod tests {
    // `use super::*` 는 gpui_kit 의 `test` 매크로까지 끌어와 `#[test]` 가 그것으로 풀린다 — 필요한 것만
    use super::{MacCtrl, PRESET_FILES, km, parse_preset, presets_with_os, translate_for_mac, user_presets_for};

    /// 두 OS 표를 모두 시험한다(맥 표는 어느 OS 에서 돌려도 만들어진다).
    const OSES: [(bool, &str); 2] = [(false, "Windows"), (true, "macOS")];

    /// 앱에 든 배치 다섯이 모두 읽히고, 적힌 명령 ID 가 모두 레지스트리에 있고 키가 해석된다(명령 ID 를 바꾸면 배치 파일도 고친다 — docs/92 MD-KEY-004).
    #[test]
    fn bundled_presets_parse_and_name_real_commands() {
        let reg = crate::build_registry().unwrap();
        for (mac, os) in OSES {
            let all = presets_with_os(&reg, Vec::new(), mac);
            let ids: Vec<&str> = all.iter().map(|p| p.preset.id.as_str()).collect();
            assert_eq!(ids, PRESET_FILES.iter().map(|(id, _)| *id).collect::<Vec<_>>(), "{os}: 배치 파일이 모두 읽힌다");
            for p in &all {
                assert!(!p.preset.title.is_empty(), "{os} {}: 제목", p.preset.id);
                for (cmd, keys) in &p.bindings {
                    assert!(reg.get(cmd).is_some(), "{os} {}: 없는 명령 {cmd}", p.preset.id);
                    for k in keys {
                        assert!(!k.trim().is_empty() && k == k.trim(), "{os} {}: {cmd} 의 빈 키 글 {k:?}", p.preset.id);
                        for stroke in k.split(' ') {
                            gpui::Keystroke::parse(stroke).unwrap_or_else(|e| panic!("{os} {}: {cmd} 키 {k:?} 해석 실패: {e}", p.preset.id));
                        }
                    }
                }
            }
        }
    }

    /// 「기본」은 다른 배치가 건드린 명령마다 레지스트리 기본 키로 되돌린다(원본 ResetDefaults) — 두 OS 표 모두.
    #[test]
    fn default_preset_resets_every_command_the_others_touch() {
        let reg = crate::build_registry().unwrap();
        for (mac, os) in OSES {
            let all = presets_with_os(&reg, Vec::new(), mac);
            let def = all.iter().find(|p| p.preset.id == "default").expect("기본 배치");
            for p in all.iter().filter(|p| p.preset.id != "default") {
                for cmd in p.bindings.keys() {
                    let spec = reg.get(cmd).unwrap();
                    assert_eq!(def.bindings.get(cmd), Some(&km::default_keystrokes(spec)), "{os}: 기본 배치가 {cmd} 를 기본 키로 되돌린다");
                }
            }
        }
    }

    /// 맥 번역 규칙: 한 타짜리 `ctrl-` 만 ⌘ 로, 두 타 조합·`mac_ctrl = "ctrl"`·Ctrl 없는 키는 그대로.
    #[test]
    fn mac_translation_rules() {
        for (from, to) in [
            ("ctrl-shift-z", "cmd-shift-z"),
            ("ctrl-/", "cmd-/"),
            ("ctrl--", "cmd--"),
            ("ctrl-alt-enter", "cmd-alt-enter"),
            ("ctrl-shift-\\", "cmd-shift-\\"),
            ("alt-shift-up", "alt-shift-up"),
            ("f3", "f3"),
            ("ctrl-k ctrl-c", "ctrl-k ctrl-c"),
        ] {
            assert_eq!(translate_for_mac(from, MacCtrl::Secondary), to, "{from}");
            assert_eq!(translate_for_mac(from, MacCtrl::Ctrl), from, "mac_ctrl=ctrl 은 그대로: {from}");
        }
    }

    /// Windows 표는 파일의 `[bindings]` 그대로, 맥 표는 `mac_skip`·`[macos]` 를 반영한다. 맥 키가 맥 예약 키(⌘Q·W·H·M·Tab·Space·,
    /// ·⌥⌘Esc·⇧⌘3/4/5)를 쓰지 않고, 한 배치 안에서 두 명령이 같은 키를 쓰지 않는다.
    #[test]
    fn mac_tables_avoid_reserved_keys_and_clashes() {
        for (id, text) in PRESET_FILES {
            let raw = toml_edit::de::from_str::<lumi_shell::keymap::preset::KeymapPreset>(text).unwrap();
            let win = parse_preset(text, false).unwrap();
            assert_eq!(win.bindings, raw.bindings, "{id}: Windows 표는 파일 그대로");
            let mac = parse_preset(text, true).unwrap();
            let mut seen: std::collections::BTreeMap<&str, &str> = Default::default();
            for (cmd, keys) in &mac.bindings {
                for k in keys {
                    for stroke in k.split(' ') {
                        let ks = gpui::Keystroke::parse(stroke).unwrap();
                        let m = &ks.modifiers;
                        let hit = (m.platform && matches!(ks.key.as_str(), "q" | "w" | "h" | "m" | "tab" | "space" | ","))
                            || (m.platform && m.alt && ks.key == "escape")
                            || (m.platform && m.shift && matches!(ks.key.as_str(), "3" | "4" | "5"));
                        assert!(!hit, "{id}: 맥 예약 키 {stroke} ({cmd})");
                    }
                    if let Some(other) = seen.insert(k.as_str(), cmd.as_str()) {
                        assert_eq!(other, cmd, "{id}: 맥에서 {k} 를 {other} 와 {cmd} 가 함께 쓴다");
                    }
                }
            }
        }
        // 알려진 결정 몇 가지
        let mac = |id: &str| parse_preset(PRESET_FILES.iter().find(|(i, _)| *i == id).unwrap().1, true).unwrap();
        let jb = mac("jetbrains");
        assert_eq!(jb.bindings["editor.select_word"], ["alt-up"], "⌘W 는 창 닫기 — 맥 IntelliJ 는 ⌥↑");
        assert_eq!(jb.bindings["editor.line_comment"], ["cmd-/"]);
        assert_eq!(jb.bindings["edit.redo"], ["cmd-shift-z"]);
        assert!(!jb.bindings.contains_key("go.bookmark_toggle"), "F11 은 맥 바탕 화면 보기 — 건드리지 않는다");
        assert_eq!(mac("vscode").bindings["editor.select_next_occurrence"], ["cmd-d"]);
        assert_eq!(mac("visualstudio").bindings["go.bookmark_toggle"], ["ctrl-k ctrl-k"], "두 타 조합은 ⌘K(명령 찾기)와 겹쳐 Ctrl 그대로");
        assert_eq!(mac("borland").bindings["edit.copy"][0], "cmd-c", "볼랜드도 맥 복사는 ⌘C");
    }

    /// 내 배치 폴더: 이름 차례로 읽고, 깨진 파일·빈 ID·앱에 든 ID 와 같은 것은 뺀다. 폴더가 없으면 빈 목록.
    /// 맥 필드가 없는 파일은 맥에서도 그대로(Ctrl), 있으면 두 OS 표가 다르다.
    #[test]
    fn user_presets_skip_broken_empty_and_builtin_ids() {
        let t = tempfile::tempdir().unwrap();
        assert!(user_presets_for(&t.path().join("없음"), false).is_empty());
        let w = |name: &str, body: &str| std::fs::write(t.path().join(name), body).unwrap();
        w(
            "b-mine.toml",
            "[preset]\nid = \"mine-b\"\ntitle = \"B\"\n\n[bindings]\n\"editor.line_start\" = [\"alt-home\"]\n\"editor.line_end\" = [\"ctrl-alt-end\"]\n\n[macos]\n\"editor.line_start\" = [\"cmd-alt-home\"]\n",
        );
        w(
            "c-mine.toml",
            "[preset]\nid = \"mine-c\"\ntitle = \"C\"\nmac_ctrl = \"secondary\"\nmac_skip = [\"editor.doc_end\"]\n\n[bindings]\n\"editor.doc_start\" = [\"ctrl-alt-home\"]\n\"editor.doc_end\" = [\"ctrl-alt-end\"]\n",
        );
        w("a-mine.toml", "[preset]\nid = \"mine-a\"\ntitle = \"A\"\n\n[bindings]\n");
        w("broken.toml", "[preset\nid = ");
        w("noid.toml", "[preset]\ntitle = \"이름만\"\n\n[bindings]\n");
        w("dup.toml", "[preset]\nid = \"vscode\"\ntitle = \"가짜\"\n\n[bindings]\n");
        w("note.txt", "[preset]\nid = \"txt\"\n");
        let reg = crate::build_registry().unwrap();
        for (mac, os) in OSES {
            let got: Vec<String> = user_presets_for(t.path(), mac).into_iter().map(|p| p.preset.id).collect();
            assert_eq!(got, ["mine-a", "mine-b", "mine-c"], "{os}");
            let all = presets_with_os(&reg, user_presets_for(t.path(), mac), mac);
            assert_eq!(all.len(), PRESET_FILES.len() + 3, "{os}: 내 배치는 앱 배치 뒤에 붙는다");
            let def = all.iter().find(|p| p.preset.id == "default").unwrap();
            assert!(def.bindings.contains_key("editor.line_start"), "{os}: 내 배치가 건드린 명령도 기본 배치가 되돌린다");
            let b = &all.iter().find(|p| p.preset.id == "mine-b").unwrap().bindings;
            assert_eq!(b["editor.line_start"], [if mac { "cmd-alt-home" } else { "alt-home" }], "{os}: [macos] 는 맥에서만");
            assert_eq!(b["editor.line_end"], ["ctrl-alt-end"], "{os}: mac_ctrl 을 안 적으면 맥에서도 Ctrl 그대로");
            let c = &all.iter().find(|p| p.preset.id == "mine-c").unwrap().bindings;
            assert_eq!(c["editor.doc_start"], [if mac { "cmd-alt-home" } else { "ctrl-alt-home" }], "{os}");
            assert_eq!(c.contains_key("editor.doc_end"), !mac, "{os}: mac_skip");
        }
    }
}
