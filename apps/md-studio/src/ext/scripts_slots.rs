//! 플러그인 바로 실행: 매니저를 열지 않고 명령 팔레트(Ctrl+K)·단축키로 실행한다.
//!
//! - 쓸 수 있는 플러그인(매니페스트가 바르고 켜 둔 것 — 기본 플러그인·내 플러그인)마다 명령 칸 `script.run_0` … `script.run_63`.
//!   팔레트 제목 `플러그인: 이름 — 설명`, 빈 칸·꺼 둔 것은 팔레트에서 빠지고, 문서가 없거나 다른 플러그인이 돌면 흐리다.
//! - 칸 ↔ 플러그인 id 는 설정 `[scripts] slots` 에 기억한다(`md_studio_scripts::slots`): 단축키 설정에서 칸에 키를 묶으면 플러그인을
//!   더하거나 지워도 키가 그 플러그인을 따라간다. 매니페스트로 키를 정하게 하지 않는다(남이 준 플러그인이 키를 가로채지 못하게).
//! - **메뉴 막대에는 두지 않는다**(2026-11-11 사용자 결정: 「플러그인」 메뉴를 만들었다가 같은 날 없앴다) — 매니저(왼쪽 활동 바 단추로
//!   여는 도구 창)의 그룹 트리가 그 자리다.
//! - 실행은 매니저의 [실행]과 같은 길(`scripts_ui::request_run`): 처음 실행·파일이 바뀐 내 플러그인은 실행 확인, 비밀값이
//!   비면 비밀값 창, 필수 입력 칸이 있으면 입력 창이 뜬다.
//! - 목록 사본은 전역([`ScriptIndex`])에 둔다 — 팔레트가 그릴 때마다 폴더를 읽지 않는다. 폴더가 바뀌면 [`refresh`].

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_scripts::slots;
use serde::Deserialize;

use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::scripts_ui::{self, Entry};

/// 칸(`index` 0부터)의 스크립트 실행.
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_scripts, no_json)]
pub(crate) struct RunScriptSlot {
    pub index: usize,
}

gpui_kit::actions!(md_scripts_more, [NewScript, AiNewScript]);

/// 칸 하나에 놓인 스크립트.
#[derive(Clone)]
pub(crate) struct SlotInfo {
    pub entry: Entry,
    pub id: String,
}

impl SlotInfo {
    /// 화면 언어의 이름(`@name:en` …) — 그릴 때마다 고르므로 언어를 바꾸면 메뉴·팔레트가 따라온다.
    pub fn name(&self) -> String {
        self.entry.found.manifest.as_ref().map(|m| m.display_name().to_string()).unwrap_or_else(|_| self.id.clone())
    }

    /// 화면 언어의 설명.
    pub fn description(&self) -> String {
        self.entry.found.manifest.as_ref().map(|m| m.shown_description().to_string()).unwrap_or_default()
    }
}

/// 칸 차례의 스크립트(빈 칸 = `None`).
#[derive(Default)]
pub(crate) struct ScriptIndex(Vec<Option<SlotInfo>>);
impl Global for ScriptIndex {}

pub(crate) fn slot(index: usize, cx: &App) -> Option<SlotInfo> {
    cx.try_global::<ScriptIndex>()?.0.get(index).cloned().flatten()
}

/// 칸에 놓였고 켜 둔 스크립트.
fn live(index: usize, cx: &App) -> Option<SlotInfo> {
    if !crate::ext::SCRIPTS_ENABLED {
        return None;
    }
    slot(index, cx).filter(|s| !scripts_ui::is_disabled(&s.id, cx))
}

/// 스크립트 id 의 칸 번호(0부터).
pub(crate) fn slot_of(id: &str, cx: &App) -> Option<usize> {
    slots::slot_of(&ext(cx).scripts.slots, id)
}

/// 팔레트 제목: `스크립트: 이름 — 설명(앞 40자)`.
fn palette_title(s: &SlotInfo) -> String {
    let desc: String = s.description().trim().lines().next().unwrap_or("").to_string();
    if desc.is_empty() {
        return t!("script.slot.palette", name = s.name());
    }
    let short: String = if desc.chars().count() > 40 { desc.chars().take(39).collect::<String>() + "…" } else { desc };
    t!("script.slot.palette_desc", name = s.name(), desc = short)
}

/// 폴더를 다시 읽어 칸을 맞추고(새 스크립트는 빈 칸으로, 없어진 것은 칸을 비운다), 메뉴에 보이는 것이 바뀌었으면 메뉴를 다시 만든다.
pub(crate) fn refresh(cx: &mut App) {
    let mut seen: Vec<String> = Vec::new();
    let mut infos: Vec<SlotInfo> = Vec::new();
    let mut broken = false;
    for e in scripts_ui::discover_all(cx) {
        let Ok(m) = e.found.manifest.clone() else {
            broken = true;
            continue;
        };
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&m.id)) {
            continue;
        }
        seen.push(m.id.clone());
        infos.push(SlotInfo { id: m.id.clone(), entry: e });
    }
    let mut table = ext(cx).scripts.slots.clone();
    // 읽지 못한 플러그인이 있으면(머리 주석을 고치다 잠깐 깨진 것일 수 있다) 지금 칸을 가진 id 는 그대로 둔다 — 비우면 그 칸의
    // 단축키가 다음에 더한 다른 플러그인으로 넘어간다(2026-11-11 검토). 다 읽히면 그때 없어진 것의 칸을 비운다.
    // 숨긴 기본 플러그인(`[scripts] hidden`)의 칸도 그대로 둔다 — 다시 보이면 같은 단축키로 돌아온다(숨긴 동안 그 칸 명령은 없다).
    let hidden = ext(cx).scripts.hidden;
    let mut keep = seen.clone();
    for id in table.iter().filter(|id| !id.is_empty()) {
        if (broken || hidden.iter().any(|h| h.eq_ignore_ascii_case(id))) && !keep.iter().any(|k| k.eq_ignore_ascii_case(id)) {
            keep.push(id.clone());
        }
    }
    if slots::assign(&mut table, &keep) {
        let t2 = table.clone();
        update_ext(cx, move |e| e.scripts.slots = t2.clone());
    }
    let by_slot: Vec<Option<SlotInfo>> =
        table.iter().map(|id| if id.is_empty() { None } else { infos.iter().find(|i| i.id.eq_ignore_ascii_case(id)).cloned() }).collect();
    let shape = |v: &[Option<SlotInfo>], cx: &App| -> Vec<Option<(String, String, bool)>> {
        v.iter().map(|s| s.as_ref().map(|s| (s.id.clone(), s.name(), scripts_ui::is_disabled(&s.id, cx)))).collect()
    };
    let before = cx.try_global::<ScriptIndex>().map(|g| shape(&g.0, cx));
    let after = shape(&by_slot, cx);
    cx.set_global(ScriptIndex(by_slot));
    if before.as_ref() != Some(&after) {
        lumi_shell::refresh_menus(cx);
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    use gpui_kit::assets::IconName as Lucide;
    for index in 0..slots::MAX_SLOTS {
        let spec = ActionSpec::new(format!("script.run_{index}"), RunScriptSlot { index })
            .dynamic_label(move |cx| live(index, cx).map(|s| s.name()))
            .palette_title(move |cx| live(index, cx).map(|s| palette_title(&s)))
            .enabled_when(move |cx| live(index, cx).is_some() && crate::area::has_docs(cx) && !scripts_ui::running(cx));
        reg.register(spec)?;
    }
    // 새로 만들기·AI 로 만들기는 매니저 안에서(메뉴·팔레트에 두지 않는다 — 2026-11-11 사용자 결정). 명령은 매니저 단추가 쓴다
    reg.register(ActionSpec::new("script.new", NewScript).icon(Lucide::Plus).hidden_in_palette())?;
    reg.register(ActionSpec::new("script.ai_new", AiNewScript).icon(Lucide::Sparkles).hidden_in_palette())?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|a: &RunScriptSlot, cx| {
        let index = a.index;
        crate::with_window(cx, move |window, cx| run_slot(index, window, cx));
    });
    cx.on_action(|_: &NewScript, cx| crate::with_window(cx, scripts_ui::new_plugin));
    cx.on_action(|_: &AiNewScript, cx| crate::with_window(cx, crate::ext::scripts_author::start_from_menu));
    refresh(cx);
}

/// 칸의 스크립트를 실행한다(첫 동작).
pub(crate) fn run_slot(index: usize, window: &mut Window, cx: &mut App) {
    let Some(s) = slot(index, cx) else { return };
    if scripts_ui::is_disabled(&s.id, cx) {
        window.push_notification(Notification::warning(t!("scriptmgr.is_disabled", name = s.name())), cx);
        return;
    }
    if !crate::area::has_docs(cx) {
        window.push_notification(Notification::info(t!("script.slot.need_doc")), cx);
        return;
    }
    let Ok(m) = s.entry.found.manifest.clone() else { return };
    let Some(op) = m.operations.first().map(|o| o.name.clone()) else {
        window.push_notification(Notification::warning(t!("scriptmgr.no_ops")), cx);
        return;
    };
    scripts_ui::request_run(s.entry.clone(), m, op, window, cx);
}
