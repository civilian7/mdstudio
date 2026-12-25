//! 사용자 단축키 재정의(키맵). 레지스트리의 **기본 키는 그대로 두고**, 명령 ID → 키 목록 재정의만 따로 들고 있다가
//! GPUI 키맵에 차이만 더한다.
//!
//! - 재정의 = `명령 ID → [키, …]`(GPUI 표기 `ctrl-alt-k`, 여러 타는 공백). 빈 목록은 "키 없음", 없는 ID 는 기본값.
//! - 새 키의 키 문맥은 그 명령의 기본 키 문맥을 그대로 쓴다(그리드 명령은 그리드 안에서만 듣는다). 기본 키가 없던
//!   명령은 문맥 없이(어디서나) 건다.
//! - 적용([`apply_overrides`]): 지금 걸린 키와 원하는 키를 비교해, 빠지는 키는 `gpui::Unbind`(같은 키·문맥·액션 이름만
//!   끄는 바인딩)로 끄고 새 키는 뒤에 더한다. GPUI 는 나중 바인딩이 이기고, `Unbind`는 그보다 앞에 등록된 것만 끈다.
//!   그래서 기본값으로 되돌릴 때도 기본 키를 다시 더하면 된다. 기본 키맵(`ActionRegistry::key_bindings`)과 다른
//!   크레이트(포크 입력란·그리드)의 키는 건드리지 않는다.
//! - 예약 키([`reserved`]): 편집기·입력란이 꼭 쓰는 키(글자, Enter, Tab, Esc, 방향 키 …, Ctrl+C/V/X/Z/Y/A),
//!   OS 키(Alt+Tab, Alt+F4 …), 메뉴 접근 키(Alt+글자)는 지정할 수 없다.
//! - 충돌([`find_conflicts`]): 같은 키(한쪽이 다른 쪽의 앞 타면 포함)이고 키 문맥이 같거나 한쪽이 문맥 없음이면 충돌이다.
//!   문맥 식이 달라도 실제 초점 더미에서 겹칠 수는 있다(예: 콘솔 안의 편집기) — 그런 숨은 겹침은 앱 UI 시험이 기본 키맵으로 본다.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::{
    App, DummyKeyboardMapper, Global, KeyBinding, KeyBindingContextPredicate, Keystroke, SharedString,
    Unbind,
};
use serde::{Deserialize, Serialize};

use crate::registry::{ActionRegistry, ActionSpec, KeySpec};

/// 사용자 재정의. `[bindings]` 절(명령 ID → 키 목록).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeymapOverrides {
    pub bindings: BTreeMap<String, Vec<String>>,
}

impl KeymapOverrides {
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&Vec<String>> {
        self.bindings.get(id)
    }
}

/// 예약 키의 종류(지정 거부 이유).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reserved {
    /// 수정 키(Shift·Ctrl·Alt …)만 눌렀다.
    ModifierOnly,
    /// 글자·Enter·Tab·Esc·방향 키 등 편집기·입력란이 쓰는 키(Ctrl·Alt 없이). F1~F24 는 된다.
    Editing,
    /// 복사·붙여넣기·실행 취소 등 편집 필수 키(Ctrl+C/X/V/Z/Y/A, Ctrl+Shift+Z).
    Clipboard,
    /// OS 가 쓰는 키(Alt+Tab, Alt+F4, Alt+Space, Ctrl+Esc, Ctrl+Alt+Delete).
    System,
    /// 메뉴 막대 접근 키(Alt+글자).
    MenuAccess(char),
    /// 수정 키 + 키가 3개를 넘는다(Ctrl+Alt+Shift+X 같은 4키 조합은 누르기 어렵다).
    TooManyKeys,
}

/// 한 타에 눌러야 하는 키 수(수정 키 + 글쇠). 3을 넘는 조합은 지정할 수 없다.
pub const MAX_KEYS_PER_STROKE: usize = 3;

/// 키 한 타의 키 수.
pub fn key_count(ks: &Keystroke) -> usize {
    let m = &ks.modifiers;
    [m.control, m.alt, m.shift, m.platform, m.function].iter().filter(|b| **b).count() + 1
}

const MODIFIER_KEYS: &[&str] = &["shift", "control", "ctrl", "alt", "option", "platform", "cmd", "super", "win", "fn", "function", "capslock"];

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n))
}

/// 키 한 타가 예약 키인가. `menu_keys`는 최상위 메뉴 접근 키(소문자).
pub fn reserved(ks: &Keystroke, menu_keys: &[char]) -> Option<Reserved> {
    let key = ks.key.to_ascii_lowercase();
    let m = &ks.modifiers;
    if key.is_empty() || MODIFIER_KEYS.contains(&key.as_str()) {
        return Some(Reserved::ModifierOnly);
    }
    if key_count(ks) > MAX_KEYS_PER_STROKE {
        return Some(Reserved::TooManyKeys);
    }
    if key == "escape" {
        return Some(if m.control || m.platform { Reserved::System } else { Reserved::Editing });
    }
    let command = m.control || m.alt || m.platform;
    if !command && !is_function_key(&key) {
        return Some(Reserved::Editing);
    }
    let only_alt = m.alt && !m.control && !m.platform && !m.shift;
    if only_alt && matches!(key.as_str(), "tab" | "f4" | "space") {
        return Some(Reserved::System);
    }
    if m.control && m.alt && key == "delete" {
        return Some(Reserved::System);
    }
    let secondary_only = m.secondary() && !m.alt && !m.function && (m.control as u8 + m.platform as u8) == 1;
    if secondary_only && !m.shift && matches!(key.as_str(), "a" | "c" | "v" | "x" | "y" | "z") {
        return Some(Reserved::Clipboard);
    }
    if secondary_only && m.shift && key == "z" {
        return Some(Reserved::Clipboard);
    }
    if only_alt && key.chars().count() == 1 {
        let c = key.chars().next().unwrap_or_default();
        if menu_keys.iter().any(|k| k.eq_ignore_ascii_case(&c)) {
            return Some(Reserved::MenuAccess(c.to_ascii_uppercase()));
        }
    }
    None
}

/// 여러 타 키(표준 표기, 공백으로 나눔)가 예약 키인가. 첫 타는 [`reserved`] 그대로, 둘째 타부터는 앞 타가 이미 명령 키라
/// 글자·편집·클립보드·메뉴 접근 키여도 된다(`Ctrl+K, 1`·`Ctrl+K, Ctrl+C` — 원본 Delphi 편집기 배치의 두 벌 조합). 수정 키만·한 타
/// 3키 넘음·OS 키는 둘째 타에서도 막는다.
pub fn chord_reserved(keystrokes: &str, menu_keys: &[char]) -> Option<Reserved> {
    keystrokes.split(' ').filter_map(|s| Keystroke::parse(s).ok()).enumerate().find_map(|(i, ks)| match reserved(&ks, menu_keys) {
        Some(Reserved::Editing | Reserved::Clipboard | Reserved::MenuAccess(_)) if i > 0 => None,
        r => r,
    })
}

/// 키 글(여러 타면 공백)을 GPUI 표준 표기로 바꾼다(`secondary-enter` → Windows `ctrl-enter`). 해석할 수 없으면 `None`.
pub fn normalize(keystrokes: &str) -> Option<String> {
    let strokes: Vec<String> = keystrokes
        .split_whitespace()
        .map(|s| Keystroke::parse(s).ok().filter(|k| !k.key.is_empty()).map(|k| k.unparse()))
        .collect::<Option<_>>()?;
    (!strokes.is_empty()).then(|| strokes.join(" "))
}

/// 화면 표시(`Ctrl+Alt+K`, 여러 타는 공백).
pub fn display(keystrokes: &str) -> String {
    keystrokes
        .split_whitespace()
        .map(|s| match Keystroke::parse(s) {
            Ok(k) => gpui_kit::component::kbd::Kbd::format(&k),
            Err(_) => s.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 키 글(여러 타면 공백)을 키캡으로: 타마다 키마다 상자(`Ctrl` `K` `Ctrl` `S`, 메뉴·팔레트·툴팁과 같은 모양 —
/// 포크 `lumi_keycap`), 타 사이는 키캡 사이보다 조금 넓게. 해석할 수 없는 타는 글자 그대로.
pub fn keycaps_element(keystrokes: &str, cx: &gpui_kit::App) -> gpui_kit::AnyElement {
    use gpui_kit::{IntoElement as _, ParentElement as _, Styled as _};
    gpui_kit::component::h_flex()
        .flex_none()
        .gap(gpui_kit::rems(gpui_kit::component::lumi_keycap::KEYCAP_GAP_REMS * 2.0))
        .children(keystrokes.split_whitespace().map(|s| match Keystroke::parse(s) {
            Ok(k) => gpui_kit::component::lumi_keycap::keycaps(&k, cx),
            Err(_) => gpui_kit::div().child(s.to_string()).into_any_element(),
        }))
        .into_any_element()
}

/// 한쪽이 다른 쪽의 앞 타들과 같으면(같은 키 포함) 겹친다(먼저 누른 쪽이 기다림 상태를 만든다).
fn strokes_overlap(a: &str, b: &str) -> bool {
    let (Some(a), Some(b)) = (normalize(a), normalize(b)) else { return false };
    let (a, b): (Vec<&str>, Vec<&str>) = (a.split(' ').collect(), b.split(' ').collect());
    let n = a.len().min(b.len());
    a[..n] == b[..n]
}

/// 문맥 식 표준 글(해석해서 다시 쓴다). `None` = 어디서나.
fn normalize_context(c: &Option<String>) -> Option<String> {
    c.as_deref().map(|s| KeyBindingContextPredicate::parse(s).map(|p| p.to_string()).unwrap_or_else(|_| s.to_string()))
}

fn contexts_overlap(a: &Option<String>, b: &Option<String>) -> bool {
    match (normalize_context(a), normalize_context(b)) {
        (None, _) | (_, None) => true,
        (Some(a), Some(b)) => a == b,
    }
}

/// 명령의 기본 키(표준 표기, 겹침 없이 등록 순서).
pub fn default_keystrokes(spec: &ActionSpec) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in spec.keys() {
        let n = normalize(&k.keystrokes).unwrap_or_else(|| k.keystrokes.clone());
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// 재정의한 키를 걸 문맥: 기본 키들의 문맥(겹침 없이 순서대로). 기본 키가 없으면 문맥 없음 하나.
pub fn override_contexts(spec: &ActionSpec) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    for k in spec.keys() {
        if !out.contains(&k.context) {
            out.push(k.context.clone());
        }
    }
    if out.is_empty() {
        out.push(None);
    }
    out
}

/// 명령의 지금 키(재정의가 있으면 그것, 없으면 기본).
pub fn effective_keys(spec: &ActionSpec, ov: &KeymapOverrides) -> Vec<KeySpec> {
    match ov.get(spec.id()) {
        None => spec.keys().to_vec(),
        Some(keys) => {
            let contexts = override_contexts(spec);
            keys.iter()
                .flat_map(|k| contexts.iter().map(move |c| KeySpec { keystrokes: k.clone(), context: c.clone() }))
                .collect()
        }
    }
}

/// 명령의 지금 키 글 목록(표준 표기, 겹침 없이).
pub fn effective_keystrokes(spec: &ActionSpec, ov: &KeymapOverrides) -> Vec<String> {
    match ov.get(spec.id()) {
        Some(keys) => keys.clone(),
        None => default_keystrokes(spec),
    }
}

/// 키 충돌 하나: 다른 명령 `id`가 같은 키를 겹치는 문맥에 쓴다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyConflict {
    pub id: SharedString,
    pub keystrokes: String,
    pub context: Option<String>,
}

/// 명령 `id`에 `keystrokes`를 걸면 겹치는 다른 명령들. 같은 액션(같은 동작을 두 자리에 놓은 명령)은 뺀다.
pub fn find_conflicts(reg: &ActionRegistry, ov: &KeymapOverrides, id: &str, keystrokes: &str) -> Vec<KeyConflict> {
    let Some(spec) = reg.get(id) else { return Vec::new() };
    let contexts = override_contexts(spec);
    let mut out: Vec<KeyConflict> = Vec::new();
    for other in reg.specs() {
        if other.id().as_ref() == id || other.action().partial_eq(spec.action()) {
            continue;
        }
        for k in effective_keys(other, ov) {
            if strokes_overlap(&k.keystrokes, keystrokes)
                && contexts.iter().any(|c| contexts_overlap(c, &k.context))
                && !out.iter().any(|c| c.id == *other.id())
            {
                out.push(KeyConflict {
                    id: other.id().clone(),
                    keystrokes: normalize(&k.keystrokes).unwrap_or(k.keystrokes.clone()),
                    context: k.context.clone(),
                });
            }
        }
    }
    out
}

/// 명령 `id`의 키를 `keys`로 정한다(표준 표기로 바꾸고, 기본과 같으면 재정의를 지운다).
pub fn set_keys(reg: &ActionRegistry, ov: &mut KeymapOverrides, id: &str, keys: Vec<String>) {
    let Some(spec) = reg.get(id) else { return };
    let mut norm: Vec<String> = Vec::new();
    for k in keys {
        let n = normalize(&k).unwrap_or(k);
        if !norm.contains(&n) {
            norm.push(n);
        }
    }
    if norm == default_keystrokes(spec) {
        ov.bindings.remove(id);
    } else {
        ov.bindings.insert(id.to_string(), norm);
    }
}

/// 지정 방법.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assign {
    /// 이 명령의 키를 이 키 하나로 바꾼다.
    Replace,
    /// 이 명령의 키에 더한다.
    Add,
}

/// 키 지정 오류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssignError {
    UnknownId,
    Invalid,
    Reserved(Reserved),
}

/// 명령 `id`에 키를 지정한다. 충돌하는 다른 명령에서는 그 키를 뺀다(`take_from_others`가 `false`면 그대로 둔다).
/// 예약 키·해석할 수 없는 키는 거부한다.
pub fn assign(
    reg: &ActionRegistry,
    ov: &mut KeymapOverrides,
    id: &str,
    keystrokes: &str,
    how: Assign,
    take_from_others: bool,
    menu_keys: &[char],
) -> Result<(), AssignError> {
    let spec = reg.get(id).ok_or(AssignError::UnknownId)?;
    let norm = normalize(keystrokes).ok_or(AssignError::Invalid)?;
    for s in norm.split(' ') {
        Keystroke::parse(s).map_err(|_| AssignError::Invalid)?;
    }
    if let Some(r) = chord_reserved(&norm, menu_keys) {
        return Err(AssignError::Reserved(r));
    }
    if take_from_others {
        for c in find_conflicts(reg, ov, id, &norm) {
            let Some(other) = reg.get(&c.id) else { continue };
            let keep: Vec<String> = effective_keystrokes(other, ov).into_iter().filter(|k| !strokes_overlap(k, &norm)).collect();
            set_keys(reg, ov, &c.id, keep);
        }
    }
    let keys = match how {
        Assign::Replace => vec![norm],
        Assign::Add => {
            let mut k = effective_keystrokes(spec, ov);
            k.push(norm);
            k
        }
    };
    set_keys(reg, ov, id, keys);
    Ok(())
}

/// 명령 `id`를 기본 키로 되돌린다. 그 기본 키를 그사이 다른 명령에 줬으면 그 명령에서 뺀다(되돌린 뒤 숨은 겹침이
/// 남지 않게). 바뀐 것이 없으면 `false`.
pub fn reset_to_default(reg: &ActionRegistry, ov: &mut KeymapOverrides, id: &str) -> bool {
    let Some(spec) = reg.get(id) else { return false };
    if ov.bindings.remove(id).is_none() {
        return false;
    }
    for key in default_keystrokes(spec) {
        for c in find_conflicts(reg, ov, id, &key) {
            let Some(other) = reg.get(&c.id) else { continue };
            let keep: Vec<String> = effective_keystrokes(other, ov).into_iter().filter(|k| !strokes_overlap(k, &key)).collect();
            set_keys(reg, ov, &c.id, keep);
        }
    }
    true
}

/// 재정의를 검사한다: 없는 명령·해석할 수 없는 키·예약 키는 빼고 경고 글을 돌려준다(손으로 고친 파일).
pub fn sanitize(reg: &ActionRegistry, ov: &KeymapOverrides, menu_keys: &[char]) -> (KeymapOverrides, Vec<String>) {
    let mut clean = KeymapOverrides::default();
    let mut warnings = Vec::new();
    for (id, keys) in &ov.bindings {
        if reg.get(id).is_none() {
            warnings.push(lumi_i18n::t!("shell.keymap.unknown_id", id = id.clone()));
            continue;
        }
        let mut good = Vec::new();
        // 그 명령의 기본 키는 예약 키여도 둔다(편집기 이동 명령의 Home·End 를 프리셋이 두 벌 조합과 함께 적는다)
        let defaults = reg.get(id).map(default_keystrokes).unwrap_or_default();
        for k in keys {
            match normalize(k) {
                None => warnings.push(lumi_i18n::t!("shell.keymap.bad_key", id = id.clone(), key = format!("{k:?}"))),
                Some(n) => {
                    let bad = if defaults.contains(&n) { None } else { chord_reserved(&n, menu_keys) };
                    match bad {
                        Some(r) => warnings.push(lumi_i18n::t!("shell.keymap.reserved", id = id.clone(), key = n.clone(), reason = format!("{r:?}"))),
                        None if !good.contains(&n) => good.push(n),
                        None => {}
                    }
                }
            }
        }
        // 키가 하나도 안 남았는데 원래 목록은 비지 않았다면(모두 잘못) 기본값으로 둔다
        if good.is_empty() && !keys.is_empty() {
            continue;
        }
        set_keys(reg, &mut clean, id, good);
    }
    (clean, warnings)
}

// ───────────────────────── GPUI 적용 ─────────────────────────

/// 지금 GPUI 키맵에 걸린 명령별 키(기본 + 적용한 재정의)와 재정의.
#[derive(Default)]
struct KeymapRuntime {
    overrides: KeymapOverrides,
    /// 명령 ID → 지금 걸린 키. 없으면 기본 키(셸 초기화 때 건 것).
    applied: BTreeMap<SharedString, Vec<KeySpec>>,
}

impl Global for KeymapRuntime {}

fn load_binding(keystrokes: &str, action: Box<dyn gpui_kit::Action>, context: &Option<String>) -> Option<KeyBinding> {
    let predicate = context.as_deref().and_then(|c| KeyBindingContextPredicate::parse(c).ok()).map(Rc::new);
    KeyBinding::load(keystrokes, action, predicate, false, None, &DummyKeyboardMapper)
        .map_err(|e| log::warn!("단축키 건너뜀 {keystrokes}: {e}"))
        .ok()
}

fn same_key(a: &KeySpec, b: &KeySpec) -> bool {
    normalize(&a.keystrokes) == normalize(&b.keystrokes) && normalize_context(&a.context) == normalize_context(&b.context)
}

/// `Unbind`(키 `k`, 문맥 `unbind_ctx`)가 문맥 `ctx`의 같은 키·같은 이름 바인딩을 끄는가(GPUI 규칙과 같다).
fn unbind_covers(unbind_ctx: &Option<String>, ctx: &Option<String>) -> bool {
    match (unbind_ctx, ctx) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(u), Some(c)) => match (KeyBindingContextPredicate::parse(u), KeyBindingContextPredicate::parse(c)) {
            (Ok(u), Ok(c)) => u.is_superset(&c),
            _ => u == c,
        },
    }
}

/// 지금 걸린 키(`applied`, 없으면 기본)에서 재정의 `ov`로 가는 데 더할 바인딩과 새 걸린 키.
///
/// 빠지는 키는 `Unbind`로 끄고, 새 키는 그 뒤에 더한다. `Unbind`는 같은 액션 이름이면 다른 명령의 바인딩도 끌 수
/// 있으므로(같은 액션 타입을 매개변수만 바꿔 쓰는 명령), 그렇게 꺼질 다른 명령의 지금 키는 다시 더한다.
pub fn plan_bindings(
    reg: &ActionRegistry,
    applied: &BTreeMap<SharedString, Vec<KeySpec>>,
    ov: &KeymapOverrides,
) -> (Vec<KeyBinding>, BTreeMap<SharedString, Vec<KeySpec>>) {
    let current = |spec: &ActionSpec| applied.get(spec.id()).cloned().unwrap_or_else(|| spec.keys().to_vec());
    let mut unbinds: Vec<(String, KeySpec)> = Vec::new(); // (액션 이름, 키)
    let mut adds: Vec<(usize, KeySpec)> = Vec::new(); // (명령 위치, 키)
    let mut next = applied.clone();
    for (ix, spec) in reg.specs().iter().enumerate() {
        let now = current(spec);
        let want = effective_keys(spec, ov);
        for k in now.iter().filter(|k| !want.iter().any(|w| same_key(w, k))) {
            unbinds.push((spec.action().name().to_string(), k.clone()));
        }
        for k in want.iter().filter(|w| !now.iter().any(|k| same_key(w, k))) {
            adds.push((ix, k.clone()));
        }
        if now.len() != want.len() || !now.iter().all(|k| want.iter().any(|w| same_key(w, k))) {
            next.insert(spec.id().clone(), want);
        }
    }
    // 끄는 바인딩에 같이 꺼질 다른 명령의 키(바뀌지 않은 것)를 다시 더한다
    for (ix, spec) in reg.specs().iter().enumerate() {
        let name = spec.action().name();
        let keep = next.get(spec.id()).cloned().unwrap_or_else(|| current(spec));
        for k in keep {
            let hit = unbinds.iter().any(|(n, u)| n == name && normalize(&u.keystrokes) == normalize(&k.keystrokes) && unbind_covers(&u.context, &k.context));
            if hit && !adds.iter().any(|(i, a)| *i == ix && same_key(a, &k)) {
                adds.push((ix, k));
            }
        }
    }
    let mut out = Vec::new();
    for (name, k) in &unbinds {
        if let Some(b) = load_binding(&k.keystrokes, Box::new(Unbind(name.clone().into())), &k.context) {
            out.push(b);
        }
    }
    for (ix, k) in adds {
        if let Some(b) = load_binding(&k.keystrokes, reg.specs()[ix].action().boxed_clone(), &k.context) {
            out.push(b);
        }
    }
    (out, next)
}

/// 지금 적용된 재정의.
pub fn current_overrides(cx: &App) -> KeymapOverrides {
    cx.try_global::<KeymapRuntime>().map(|r| r.overrides.clone()).unwrap_or_default()
}

/// 최상위 메뉴 접근 키(예약 키 검사용).
pub fn menu_access_keys(cx: &App) -> Vec<char> {
    ActionRegistry::global(cx).top_menu_access_keys(lumi_i18n::global())
}

/// 재정의를 GPUI 키맵에 적용한다(차이만). 검사([`sanitize`])는 부르는 쪽이 먼저 한다. 메뉴 키캡·도구 모음 툴팁이
/// 바로 바뀌도록 메뉴를 다시 만든다.
pub fn apply_overrides(cx: &mut App, ov: KeymapOverrides) {
    let applied = cx.try_global::<KeymapRuntime>().map(|r| r.applied.clone()).unwrap_or_default();
    let (bindings, next) = plan_bindings(ActionRegistry::global(cx), &applied, &ov);
    if !bindings.is_empty() {
        log::info!("단축키 재정의 적용: 바인딩 {}개", bindings.len());
        cx.bind_keys(bindings);
    }
    cx.set_global(KeymapRuntime { overrides: ov, applied: next });
    crate::refresh_menus(cx);
}

/// 명령의 지금 키(표시용, 표준 표기).
pub fn current_keystrokes(cx: &App, id: &str) -> Vec<String> {
    let ov = current_overrides(cx);
    ActionRegistry::global(cx).get(id).map(|s| effective_keystrokes(s, &ov)).unwrap_or_default()
}

pub mod preset;

#[cfg(test)]
mod tests;
