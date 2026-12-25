//! 주 도구 모음 사용자 지정(델파이 앱의 "도구 모음 오른쪽 누르기 → 보일 단추 고르기").
//!
//! - **후보** = 메뉴 막대에 있는 모든 명령(`menu(...)`로 등록. 동적 슬롯 `…_<번호>` — 최근 파일·창 탭·북마크·외부 도구·
//!   사용자 AI 함수 — 은 뺀다) + 도구 모음에만 있는 명령. **기본 보이는 집합** = `.toolbar()`가 붙은 명령.
//! - 설정 `[toolbar]`: `hidden`(기본 집합에서 숨긴 ID) · `added`(후보에서 올린 ID, 순서 = 단추 순서) · `order`(기본 묶음 안
//!   순서 재정의). **보이는 목록 전체가 아니라 기본과의 차이를 저장한다**: 새 판에서 `.toolbar()`가 붙은 명령은 사용자가 손대지
//!   않아도 보인다(보이는 목록을 통째로 저장하면 새 단추가 영영 숨는다). 모르는 ID(다른 판·사라진 명령)는 무시하되 지우지 않는다.
//! - 깨진 값(형식이 다른 값·문자열 아닌 항목)은 그 값만 기본으로 읽는다(설정 파일 전체를 버리지 않는다).
//! - [`arrange`]는 툴킷 독립 배치 계산이다: 숨긴 단추를 빼고, 비게 된 묶음과 그 구분선을 함께 접는다(연속·앞뒤 구분선 없음).
//!   올린 명령은 기본 묶음들 뒤 한 묶음([`ADDED_GROUP`])에 `added` 순서로 놓인다.
//! - 우클릭 메뉴는 [`menu`], 찾기 + 메뉴별 목록 편집기(설정 대화상자 「도구 모음·단추」 쪽, `toolbar.customize`)는 [`editor`].

pub mod editor;
pub mod menu;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::{App, SharedString};
use serde::{Deserialize, Deserializer, Serialize};

use crate::prefs::{shell_prefs, update_shell_prefs};
use crate::registry::ActionRegistry;

/// 메뉴 항목이 이보다 많으면 묶음마다 하위 메뉴(▸)로 접는다.
pub const FLAT_MENU_LIMIT: usize = 20;
/// 올린 명령 묶음 이름(기본 묶음 뒤).
pub const ADDED_GROUP: &str = "+added";
/// 아이콘 없는 명령의 글자 단추 최대 글자 수(넘치면 `…`).
pub const LABEL_MAX_CHARS: usize = 12;

/// 설정 `[toolbar]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolbarPrefs {
    /// 기본 집합에서 숨긴 명령 ID(정렬·중복 없음으로 저장).
    #[serde(deserialize_with = "lenient_ids", skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// 후보에서 올린 명령 ID(순서 = 단추 순서, 중복 없음).
    #[serde(deserialize_with = "lenient_list", skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
    /// 기본 묶음 안 순서 재정의(명령 ID → 순서). 없는 ID 는 등록 순서.
    #[serde(deserialize_with = "lenient_order", skip_serializing_if = "BTreeMap::is_empty")]
    pub order: BTreeMap<String, u32>,
    /// 묶음(밴드) 단위 보임 재정의(묶음 이름 → 보임). 없는 묶음은 앱이 정한 기본([`set_group_defaults`], 없으면 보임).
    /// 델파이 MDStudio 의 「보기 ▸ 도구 모음 ▸ 밴드 켜기/끄기」(MD_BANDS). 이 칸을 쓰지 않는 앱은 동작이 그대로다.
    #[serde(deserialize_with = "lenient_groups", skip_serializing_if = "BTreeMap::is_empty")]
    pub groups: BTreeMap<String, bool>,
}

impl ToolbarPrefs {
    pub fn is_default(&self) -> bool {
        self.hidden.is_empty() && self.added.is_empty() && self.order.is_empty() && self.groups.is_empty()
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|h| h == id)
    }

    pub fn is_added(&self, id: &str) -> bool {
        self.added.iter().any(|h| h == id)
    }

    /// 보이는가. `default` = 기본 집합(`.toolbar()`) 명령인가.
    pub fn shows(&self, id: &str, default: bool) -> bool {
        if default { !self.is_hidden(id) } else { self.is_added(id) }
    }

    /// 보임을 정한다. 기본 명령은 `hidden`, 그 밖은 `added`(맨 뒤에 붙임)를 바꾼다.
    pub fn set_shown(&mut self, id: &str, default: bool, show: bool) {
        if default {
            self.hidden.retain(|h| h != id);
            if !show {
                self.hidden.push(id.to_string());
                self.hidden.sort();
            }
        } else if show {
            if !self.is_added(id) {
                self.added.push(id.to_string());
            }
        } else {
            self.added.retain(|h| h != id);
        }
    }

    /// 보임/숨김을 바꾼다. 지금 보이는지 돌려준다.
    pub fn toggle(&mut self, id: &str, default: bool) -> bool {
        let show = !self.shows(id, default);
        self.set_shown(id, default, show);
        show
    }

    /// 기본값으로: `known`(지금 앱이 아는 명령)의 숨김·추가·순서만 지운다. 모르는 ID 는 남긴다.
    pub fn reset(&mut self, known: &BTreeSet<String>) {
        self.hidden.retain(|h| !known.contains(h));
        self.added.retain(|h| !known.contains(h));
        self.order.retain(|k, _| !known.contains(k));
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Lenient<T> {
    Ok(T),
    Bad(serde::de::IgnoredAny),
}

impl<T> Lenient<T> {
    fn ok(self) -> Option<T> {
        match self {
            Lenient::Ok(v) => Some(v),
            Lenient::Bad(_) => None,
        }
    }
}

fn lenient_strings<'de, D: Deserializer<'de>>(d: D, what: &str) -> Result<Vec<String>, D::Error> {
    let Some(list) = Lenient::<Vec<Lenient<String>>>::deserialize(d)?.ok() else {
        log::warn!("설정 [toolbar] {what} 형식이 맞지 않아 기본값(빈 목록)으로 읽음");
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = Vec::new();
    for id in list.into_iter().filter_map(Lenient::ok) {
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

fn lenient_ids<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let mut ids = lenient_strings(d, "hidden")?;
    ids.sort();
    Ok(ids)
}

fn lenient_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    lenient_strings(d, "added")
}

fn lenient_order<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, u32>, D::Error> {
    let Some(map) = Lenient::<BTreeMap<String, Lenient<u32>>>::deserialize(d)?.ok() else {
        log::warn!("설정 [toolbar] order 형식이 맞지 않아 기본값으로 읽음");
        return Ok(BTreeMap::new());
    };
    Ok(map.into_iter().filter_map(|(k, v)| v.ok().map(|v| (k, v))).collect())
}

fn lenient_groups<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, bool>, D::Error> {
    let Some(map) = Lenient::<BTreeMap<String, Lenient<bool>>>::deserialize(d)?.ok() else {
        log::warn!("설정 [toolbar] groups 형식이 맞지 않아 기본값으로 읽음");
        return Ok(BTreeMap::new());
    };
    Ok(map.into_iter().filter_map(|(k, v)| v.ok().map(|v| (k, v))).collect())
}

/// [`ShellPrefs::toolbar`](crate::ShellPrefs) 필드 읽기(형식이 통째로 다르면 기본값).
pub(crate) fn lenient_prefs<'de, D: Deserializer<'de>>(d: D) -> Result<ToolbarPrefs, D::Error> {
    Ok(Lenient::<ToolbarPrefs>::deserialize(d)?.ok().unwrap_or_else(|| {
        log::warn!("설정 [toolbar] 형식이 맞지 않아 기본값으로 읽음");
        ToolbarPrefs::default()
    }))
}

/// 도구 모음 항목 하나(배치 계산 입력).
#[derive(Clone, Debug, PartialEq)]
pub enum Piece<W> {
    /// 레지스트리 명령(숨길 수 있다).
    Action(SharedString),
    /// 앱 위젯(데이터 소스 고르기 등). 늘 보인다.
    Widget(W),
}

/// 배치 결과 한 칸.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot<W> {
    Action(SharedString),
    Widget(W),
    Separator,
    /// 늘어나는 빈 칸: 뒤의 칸은 오른쪽 끝 묶음이다([`arrange_with`]의 `ends`). 많아야 하나, 앞에 구분선이 붙지 않는다.
    Spacer,
}

/// 도구 모음 배치: `(묶음, 등록 순서, 항목)` 목록 → 그릴 칸 목록.
///
/// 묶음 순서는 등록 순서(묶음 안 가장 작은 값)로 고정하고(재정의로 묶음이 옮겨 다니지 않게), 묶음 안은 `prefs.order`
/// 재정의 → 등록 순서. 숨긴 명령을 빼고 빈 묶음은 구분선째 접는다.
pub fn arrange<W>(pieces: Vec<(SharedString, u32, Piece<W>)>, prefs: &ToolbarPrefs) -> Vec<Slot<W>> {
    arrange_with(pieces, prefs, &BTreeSet::new())
}

/// [`arrange`] + 오른쪽 끝 묶음: `ends`에 든 묶음은 (자기들끼리 같은 규칙의 차례로) 모든 왼쪽 묶음 — 올린 명령 묶음 포함 — 뒤에
/// 놓이고, 그 앞에 [`Slot::Spacer`] 하나가 든다(구분선 대신). 보이는 오른쪽 칸이 없으면 빈 칸도 없다.
pub fn arrange_with<W>(
    pieces: Vec<(SharedString, u32, Piece<W>)>,
    prefs: &ToolbarPrefs,
    ends: &BTreeSet<SharedString>,
) -> Vec<Slot<W>> {
    let mut rank: BTreeMap<SharedString, u32> = BTreeMap::new();
    for (g, o, _) in &pieces {
        let e = rank.entry(g.clone()).or_insert(*o);
        *e = (*e).min(*o);
    }
    let effective = |g: &SharedString, o: u32, p: &Piece<W>| match p {
        Piece::Action(id) if g.as_ref() != ADDED_GROUP => prefs.order.get(id.as_ref()).copied().unwrap_or(o),
        _ => o,
    };
    let mut keyed: Vec<((bool, u32, SharedString, u32, u32), Piece<W>)> = pieces
        .into_iter()
        .map(|(g, o, p)| ((ends.contains(&g), rank[&g], g.clone(), effective(&g, o, &p), o), p))
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::new();
    let mut last: Option<SharedString> = None;
    let mut in_end = false;
    for ((end, _, group, _, _), piece) in keyed {
        let slot = match piece {
            Piece::Action(id) if group.as_ref() != ADDED_GROUP && prefs.is_hidden(&id) => continue,
            Piece::Action(id) => Slot::Action(id),
            Piece::Widget(w) => Slot::Widget(w),
        };
        if end && !in_end {
            in_end = true;
            out.push(Slot::Spacer);
        } else if last.as_ref().is_some_and(|l| *l != group) {
            out.push(Slot::Separator);
        }
        last = Some(group);
        out.push(slot);
    }
    out
}

/// 메뉴 한 줄(툴킷 독립).
#[derive(Clone, Debug, PartialEq)]
pub enum MenuRow {
    /// 보임 체크 항목(명령 ID).
    Toggle(SharedString),
    Separator,
    /// 묶음 하위 메뉴(▸): 묶음 이름과 그 안의 명령 ID.
    Group { group: SharedString, ids: Vec<SharedString> },
}

/// 지금 도구 모음 집합(기본 명령 전부 + 올린 명령) → 메뉴 줄. 도구 모음과 같은 묶음 순서·구분선이다. 항목이
/// [`FLAT_MENU_LIMIT`] 이하면 평평하게, 넘으면 묶음마다 하위 메뉴로(팝업 최대 높이 = 창 높이 − 80px 안에 들게 — 스크롤바 없는
/// 메뉴라 넘치면 휠로만 보인다).
pub fn menu_rows(items: &[(SharedString, u32, SharedString)], prefs: &ToolbarPrefs, flat_limit: usize) -> Vec<MenuRow> {
    menu_rows_with(items, prefs, flat_limit, &BTreeSet::new())
}

/// [`menu_rows`] + 오른쪽 끝 묶음(도구 모음과 같은 차례: 오른쪽 묶음이 뒤, 빈 칸 자리는 구분선).
pub fn menu_rows_with(
    items: &[(SharedString, u32, SharedString)],
    prefs: &ToolbarPrefs,
    flat_limit: usize,
    ends: &BTreeSet<SharedString>,
) -> Vec<MenuRow> {
    let all = ToolbarPrefs { order: prefs.order.clone(), ..Default::default() };
    let pieces = items.iter().map(|(g, o, id)| (g.clone(), *o, Piece::<()>::Action(id.clone()))).collect();
    let slots = arrange_with(pieces, &all, ends);
    if items.len() <= flat_limit {
        return slots
            .into_iter()
            .map(|s| match s {
                Slot::Action(id) => MenuRow::Toggle(id),
                _ => MenuRow::Separator,
            })
            .collect();
    }
    let group_of: BTreeMap<&str, &SharedString> = items.iter().map(|(g, _, id)| (id.as_ref(), g)).collect();
    let mut rows: Vec<MenuRow> = Vec::new();
    for s in slots {
        let Slot::Action(id) = s else { continue };
        let g = group_of[id.as_ref()].clone();
        match rows.last_mut() {
            Some(MenuRow::Group { group, ids }) if *group == g => ids.push(id),
            _ => rows.push(MenuRow::Group { group: g, ids: vec![id] }),
        }
    }
    rows
}

/// 대화상자가 정한 기본 명령 순서 → `order` 재정의. 묶음 안 순서가 등록 그대로인 묶음은 재정의를 두지 않는다.
pub fn orders_for_sequence(items: &[(SharedString, u32, SharedString)], sequence: &[SharedString]) -> BTreeMap<String, u32> {
    let mut groups: Vec<&SharedString> = Vec::new();
    for (g, _, _) in items {
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    let mut out = BTreeMap::new();
    for g in groups {
        let mut default: Vec<(u32, &SharedString)> = items.iter().filter(|(x, ..)| x == g).map(|(_, o, id)| (*o, id)).collect();
        default.sort();
        let default: Vec<&SharedString> = default.into_iter().map(|(_, id)| id).collect();
        let seq: Vec<&SharedString> = sequence.iter().filter(|id| default.contains(id)).collect();
        if seq.len() == default.len() && seq != default {
            for (i, id) in seq.into_iter().enumerate() {
                out.insert(id.to_string(), (i as u32 + 1) * 10);
            }
        }
    }
    out
}

/// 도구 모음 후보 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub id: SharedString,
    /// 메뉴 경로(`edit/lines`). 도구 모음에만 있는 명령은 `None`.
    pub menu: Option<String>,
    /// 메뉴 막대 순서 정렬 키(경로 마디마다 메뉴 순서, 끝은 항목 순서).
    pub sort: Vec<u32>,
    /// 기본 집합 자리(`.toolbar()`의 묶음·순서).
    pub default: Option<(SharedString, u32)>,
}

/// 동적 슬롯(`file.recent_3`·`window.tab_0`·`bookmarks.item_2`·`tools.external_1`·`ai.user_fn_4`): 이름이 실행 중에 바뀌고
/// 가리키는 대상이 사용자 자료라 단추로 고정할 수 없다.
pub fn is_dynamic_slot(id: &str, has_dynamic_label: bool) -> bool {
    has_dynamic_label && id.rsplit_once('_').is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// 레지스트리 → 후보 목록(메뉴 막대 순서, 도구 모음에만 있는 명령은 끝).
pub fn candidates(cx: &App) -> Vec<Candidate> {
    let reg = ActionRegistry::global(cx);
    let mut out: Vec<Candidate> = reg
        .specs()
        .iter()
        .filter(|s| s.menu_placement().is_some() || s.toolbar_placement().is_some() || s.is_toolbar_candidate())
        .filter(|s| !is_dynamic_slot(s.id(), s.dynamic_title(cx).is_some()))
        .map(|s| {
            let sort = match s.menu_placement() {
                Some(m) => {
                    let mut key = Vec::new();
                    let mut prefix = String::new();
                    for seg in m.path.split('/') {
                        if !prefix.is_empty() {
                            prefix.push('/');
                        }
                        prefix.push_str(seg);
                        key.push(reg.menu_path_order(&prefix).unwrap_or(u32::MAX - 1));
                    }
                    key.push(m.order);
                    key
                }
                None => vec![u32::MAX],
            };
            Candidate {
                id: s.id().clone(),
                menu: s.menu_placement().map(|m| m.path.clone()),
                sort,
                default: s.toolbar_placement().cloned(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.sort.cmp(&b.sort).then_with(|| a.id.cmp(&b.id)));
    out
}

/// 지금 도구 모음 집합(보임과 무관): 기본 명령 전부 + 올린 명령(`added` 순서, 모르는 ID·기본 명령은 건너뜀). (묶음, 순서, ID).
pub fn current_items(cands: &[Candidate], prefs: &ToolbarPrefs) -> Vec<(SharedString, u32, SharedString)> {
    let mut out: Vec<(SharedString, u32, SharedString)> =
        cands.iter().filter_map(|c| c.default.as_ref().map(|(g, o)| (g.clone(), *o, c.id.clone()))).collect();
    let base = u32::MAX / 2;
    let mut n = 0u32;
    for id in &prefs.added {
        if let Some(c) = cands.iter().find(|c| c.id.as_ref() == id.as_str() && c.default.is_none()) {
            out.push((SharedString::from(ADDED_GROUP), base + n, c.id.clone()));
            n += 1;
        }
    }
    out
}

/// 그릴 배치 입력: [`current_items`]를 [`arrange`] 조각으로.
pub fn toolbar_pieces<W>(cands: &[Candidate], prefs: &ToolbarPrefs) -> Vec<(SharedString, u32, Piece<W>)> {
    current_items(cands, prefs).into_iter().map(|(g, o, id)| (g, o, Piece::Action(id))).collect()
}

/// 레지스트리의 기본 도구 모음 명령: (묶음, 등록 순서, ID).
pub fn registry_items(cx: &App) -> Vec<(SharedString, u32, SharedString)> {
    candidates(cx).into_iter().filter_map(|c| c.default.map(|(g, o)| (g, o, c.id))).collect()
}

/// 지금 앱이 아는 후보 명령 ID.
pub fn known_ids(cx: &App) -> BTreeSet<String> {
    candidates(cx).into_iter().map(|c| c.id.to_string()).collect()
}

/// 기본 집합 명령인가.
pub fn is_default_id(cx: &App, id: &str) -> bool {
    ActionRegistry::global(cx).get(id).is_some_and(|s| s.toolbar_placement().is_some())
}

/// 어느 단추 줄의 집합을 고치는가(같은 메뉴·후보 목록을 주 도구 모음과 활동 바가 함께 쓴다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Toolbar,
    Activity,
    /// 앱이 그리는 편집기 도구 모음(문서 바로 위 줄, [`set_editor_toolbar`]로 기본 구성을 알린 앱만). 설정 `[editor_toolbar]`.
    EditorToolbar,
}

impl Target {
    pub fn prefs(self, cx: &App) -> ToolbarPrefs {
        match self {
            Target::Toolbar => shell_prefs(cx).toolbar.clone(),
            Target::Activity => shell_prefs(cx).activity.clone(),
            Target::EditorToolbar => shell_prefs(cx).editor_toolbar.clone(),
        }
    }

    /// 이 줄의 기본 집합 명령인가.
    pub fn is_default(self, cx: &App, id: &str) -> bool {
        if self == Target::EditorToolbar {
            return editor_default(cx, id).is_some();
        }
        ActionRegistry::global(cx).get(id).is_some_and(|s| match self {
            Target::Toolbar => s.toolbar_placement().is_some(),
            Target::Activity => s.activity_placement().is_some(),
            Target::EditorToolbar => false,
        })
    }

    /// 편집기 위젯 ID 앞붙이(`lumi-tb` / `lumi-ab` / `lumi-etb`).
    pub fn id_prefix(self) -> &'static str {
        match self {
            Target::Toolbar => "lumi-tb",
            Target::Activity => "lumi-ab",
            Target::EditorToolbar => "lumi-etb",
        }
    }

    fn prefs_mut(self, p: &mut crate::ShellPrefs) -> &mut ToolbarPrefs {
        match self {
            Target::Toolbar => &mut p.toolbar,
            Target::Activity => &mut p.activity,
            Target::EditorToolbar => &mut p.editor_toolbar,
        }
    }
}

/// 편집기 도구 모음 정의(앱이 알린다): 기본 단추 (묶음, 순서, ID)와 늘 고정인 명령(사용자 지정 후보에서 뺀다).
#[derive(Default)]
struct EditorToolbarDef {
    items: Vec<(SharedString, u32, SharedString)>,
    fixed: BTreeSet<String>,
}

impl gpui_kit::Global for EditorToolbarDef {}

/// 앱이 그리는 편집기 도구 모음의 기본 구성을 알린다(앱 시작 때 한 번). `items` = (묶음, 순서, 명령 ID): 묶음은 줄의 묶음(밴드 —
/// 묶음째 보임은 [`group_shown`] 그대로), `fixed` = 줄에 늘 있는 명령(보기 형태·매크로 단추 등 — 후보에서 뺀다). 사용자가 고친 차이는
/// 설정 `[editor_toolbar]`(`hidden`·`added`·`order`)에 주 도구 모음과 같은 꼴로 저장한다.
pub fn set_editor_toolbar(cx: &mut App, items: &[(&str, u32, &str)], fixed: &[&str]) {
    cx.set_global(EditorToolbarDef {
        items: items.iter().map(|(g, o, id)| (SharedString::from(g.to_string()), *o, SharedString::from(id.to_string()))).collect(),
        fixed: fixed.iter().map(|s| s.to_string()).collect(),
    });
}

/// 앱이 정한 편집기 도구 모음 후보 규칙(`더 추가`·사용자 지정 왼쪽 목록에 나올 명령).
struct EditorCandidateFilter(std::rc::Rc<dyn Fn(&crate::registry::ActionSpec) -> bool>);
impl gpui_kit::Global for EditorCandidateFilter {}

/// 편집기 도구 모음에 **올릴 수 있는 명령**을 앱이 정한다(없으면 메뉴 막대의 아이콘 있는 명령 전부). 문서를 고치는 줄에 파일·보기·
/// 도움말 같은 앱 수준 명령이 후보로 섞이지 않게 한다. 기본 단추와 이미 올려 둔 명령은 규칙과 무관하게 남는다.
pub fn set_editor_candidate_filter(cx: &mut App, allow: impl Fn(&crate::registry::ActionSpec) -> bool + 'static) {
    cx.set_global(EditorCandidateFilter(std::rc::Rc::new(allow)));
}

/// 편집기 도구 모음 기본 자리(묶음, 순서).
fn editor_default(cx: &App, id: &str) -> Option<(SharedString, u32)> {
    cx.try_global::<EditorToolbarDef>()?.items.iter().find(|(_, _, i)| i.as_ref() == id).map(|(g, o, _)| (g.clone(), *o))
}

/// 편집기 도구 모음 후보: 메뉴 막대의 명령(동적 슬롯 제외) 중 아이콘이 있는 것 + 기본 단추, `default` = 편집기 줄 기본 자리.
/// 늘 고정인 명령은 뺀다. 차례는 메뉴 막대 차례(메뉴에 없는 기본 단추는 끝).
pub fn editor_candidates(cx: &App) -> Vec<Candidate> {
    let Some(def) = cx.try_global::<EditorToolbarDef>() else { return Vec::new() };
    let reg = ActionRegistry::global(cx);
    let allow = cx.try_global::<EditorCandidateFilter>().map(|f| f.0.clone());
    let added = shell_prefs(cx).editor_toolbar.added.clone();
    let mut out: Vec<Candidate> = candidates(cx)
        .into_iter()
        .filter(|c| !def.fixed.contains(c.id.as_ref()))
        .filter(|c| reg.get(&c.id).is_some_and(|s| s.icon_name().is_some()) || editor_default(cx, &c.id).is_some())
        // 앱 규칙: 기본 단추·이미 올린 명령은 늘 남기고, 그 밖은 앱이 허락한 명령만
        .filter(|c| {
            editor_default(cx, &c.id).is_some()
                || added.iter().any(|a| a.as_str() == c.id.as_ref())
                || allow.as_ref().is_none_or(|f| reg.get(&c.id).is_some_and(|s| f(s)))
        })
        .map(|mut c| {
            c.default = editor_default(cx, &c.id);
            c
        })
        .collect();
    for (g, o, id) in &def.items {
        if !out.iter().any(|c| &c.id == id) && reg.get(id).is_some() {
            out.push(Candidate { id: id.clone(), menu: None, sort: vec![u32::MAX], default: Some((g.clone(), *o)) });
        }
    }
    out
}

/// 편집기 도구 모음에 그릴 칸(툴킷 독립 배치 결과). `group_on` = 묶음(밴드)이 지금 보이는가 — 꺼진 묶음은 단추째 빠지고
/// 구분선도 접힌다. 올린 명령은 늘 맨 뒤 한 묶음([`ADDED_GROUP`]).
pub fn editor_slots(cands: &[Candidate], prefs: &ToolbarPrefs, group_on: impl Fn(&str) -> bool) -> Vec<Slot<()>> {
    let pieces = toolbar_pieces::<()>(cands, prefs).into_iter().filter(|(g, ..)| g.as_ref() == ADDED_GROUP || group_on(g)).collect();
    arrange(pieces, prefs)
}

/// 편집기 도구 모음 지금 보일 칸(설정·묶음 보임 반영).
pub fn editor_toolbar_slots(cx: &App) -> Vec<Slot<()>> {
    let prefs = shell_prefs(cx).editor_toolbar.clone();
    editor_slots(&editor_candidates(cx), &prefs, |g| group_shown(cx, g))
}

/// 편집기 도구 모음을 기본값(기본 구성, 등록 순서)으로. 모르는 ID 는 남긴다. 묶음(밴드) 켜기/끄기는 건드리지 않는다.
pub fn reset_editor(cx: &mut App) {
    let known: BTreeSet<String> = editor_candidates(cx).into_iter().map(|c| c.id.to_string()).collect();
    update_shell_prefs(cx, |p| p.editor_toolbar.reset(&known));
    cx.refresh_windows();
}

/// 편집기 도구 모음 사용자 지정 메뉴를 연다(줄 오른쪽 누르기). `position` 없으면 셸 도구 모음 메뉴 자리.
pub fn open_editor_menu(cx: &mut App, position: Option<gpui_kit::Point<gpui_kit::Pixels>>) {
    crate::with_workbench(cx, move |wb, window, cx| wb.open_editor_toolbar_menu(position, window, cx));
}

/// 앱이 편집기 도구 모음을 알렸는가([`set_editor_toolbar`]). 설정 「도구 모음·단추」 쪽이 탭을 보일지 정한다.
pub fn has_editor_toolbar(cx: &App) -> bool {
    cx.try_global::<EditorToolbarDef>().is_some()
}

/// 탭·패널 자체 도구 줄(콘솔 머리 줄의 실행·중지·Tx 등)에 이미 단추가 있는 명령 ID. 앱이 시작 때 등록한다.
#[derive(Default)]
struct TabToolbarCommands(BTreeSet<String>);

impl gpui_kit::Global for TabToolbarCommands {}

/// 탭·패널 도구 줄에 이미 있는 명령을 알린다(사용자 지정 목록에 "탭 툴바에 있음" 표시만 한다, 막지 않는다).
pub fn register_tab_toolbar_commands(cx: &mut App, ids: &[&str]) {
    let mut set = cx.try_global::<TabToolbarCommands>().map(|g| g.0.clone()).unwrap_or_default();
    set.extend(ids.iter().map(|s| s.to_string()));
    cx.set_global(TabToolbarCommands(set));
}

/// 이 명령이 `target` 말고 **다른 단추 줄에 이미 있으면** 그 줄 이름(문구). 중복 알림 표시용.
pub fn elsewhere(cx: &App, id: &str, target: Target) -> Option<String> {
    let tr = lumi_i18n::global();
    if cx.try_global::<TabToolbarCommands>().is_some_and(|g| g.0.contains(id)) {
        return Some(tr.tr("shell.toolbar.elsewhere.tab"));
    }
    match target {
        Target::Toolbar if is_shown_in(cx, id, Target::Activity) => {
            Some(tr.tr("shell.toolbar.elsewhere.activity"))
        }
        Target::Activity if is_shown_in(cx, id, Target::Toolbar) => Some(tr.tr("shell.toolbar.elsewhere.main")),
        Target::EditorToolbar if is_shown_in(cx, id, Target::Activity) => {
            Some(tr.tr("shell.toolbar.elsewhere.activity"))
        }
        _ => None,
    }
}

/// 도구 모음에 보이는가(설정 기준).
pub fn is_shown(cx: &App, id: &str) -> bool {
    is_shown_in(cx, id, Target::Toolbar)
}

pub fn is_shown_in(cx: &App, id: &str, target: Target) -> bool {
    let default = target.is_default(cx, id);
    // 활동 바: 개발자가 지정하지 않은 명령(예전 설정에 올려 둔 값)은 설정에 남아도 보이지 않는다
    if target == Target::Activity && !default {
        return false;
    }
    target.prefs(cx).shows(id, default)
}

/// 단추 하나 보임/숨김을 바꾸고 다시 그린다(설정은 조용해진 뒤 저장).
pub fn toggle(cx: &mut App, id: &str) {
    toggle_in(cx, id, Target::Toolbar);
}

pub fn toggle_in(cx: &mut App, id: &str, target: Target) {
    let default = target.is_default(cx, id);
    // 활동 바에는 개발자가 지정한 명령만 나온다 — 사용자가 다른 명령을 올릴 수 없다(2026-11-09)
    if target == Target::Activity && !default {
        return;
    }
    update_shell_prefs(cx, |p| {
        target.prefs_mut(p).toggle(id, default);
    });
    cx.refresh_windows();
}

/// 도구 모음을 기본값(기본 집합만 보임, 등록 순서)으로.
pub fn reset(cx: &mut App) {
    let known = known_ids(cx);
    update_shell_prefs(cx, |p| {
        p.toolbar.reset(&known);
        p.toolbar.groups.clear();
    });
    cx.refresh_windows();
}

/// 앱이 정한 묶음(밴드) 기본 보임. 등록하지 않은 묶음은 보인다.
#[derive(Default)]
struct GroupDefaults(BTreeMap<String, bool>);

impl gpui_kit::Global for GroupDefaults {}

/// 묶음(밴드) 기본 보임을 정한다(앱 시작 때 한 번). 예: 델파이 MDStudio 는 찾기·표·도구·문서·북마크 밴드를 처음에 접어 둔다.
/// 이 함수를 부르지 않고 [`set_group_shown`]도 쓰지 않는 앱(SQLStudio)은 모든 묶음이 보인다 — 예전과 같다.
pub fn set_group_defaults(cx: &mut App, defaults: &[(&str, bool)]) {
    cx.set_global(GroupDefaults(defaults.iter().map(|(g, v)| (g.to_string(), *v)).collect()));
}

/// 묶음 기본 보임(앱이 정하지 않았으면 보임).
pub fn group_default(cx: &App, group: &str) -> bool {
    cx.try_global::<GroupDefaults>().and_then(|d| d.0.get(group).copied()).unwrap_or(true)
}

/// 묶음 보임(재정의 → 기본). 순수 판정: [`group_visible`].
pub fn group_shown(cx: &App, group: &str) -> bool {
    group_visible(&shell_prefs(cx).toolbar, group, group_default(cx, group))
}

/// 묶음 보임 판정(툴킷 독립). 올린 명령 묶음([`ADDED_GROUP`])은 늘 보인다.
pub fn group_visible(prefs: &ToolbarPrefs, group: &str, default: bool) -> bool {
    group == ADDED_GROUP || prefs.groups.get(group).copied().unwrap_or(default)
}

/// 묶음 보임을 정하고 다시 그린다. 기본과 같으면 재정의를 지운다(차이만 저장).
pub fn set_group_shown(cx: &mut App, group: &str, show: bool) {
    let default = group_default(cx, group);
    let group = group.to_string();
    update_shell_prefs(cx, move |p| {
        if show == default {
            p.toolbar.groups.remove(&group);
        } else {
            p.toolbar.groups.insert(group.clone(), show);
        }
    });
    cx.refresh_windows();
}

/// 묶음 보임을 뒤집는다. 지금 보이는지 돌려준다.
pub fn toggle_group(cx: &mut App, group: &str) -> bool {
    let show = !group_shown(cx, group);
    set_group_shown(cx, group, show);
    show
}

/// 묶음 이름(문구 `toolbar.group.<묶음>`, 올린 명령은 `shell.toolbar.group.added`, 없으면 묶음 이름 그대로).
pub fn group_title(group: &str) -> String {
    let key = if group == ADDED_GROUP { "shell.toolbar.group.added".to_string() } else { format!("toolbar.group.{group}") };
    let tr = lumi_i18n::global();
    if tr.has(&key) { tr.tr(&key) } else { group.to_string() }
}

/// 메뉴 경로 이름(`편집 ▸ 줄`). 도구 모음에만 있는 명령은 "도구 모음".
pub fn menu_path_title(cx: &App, path: Option<&str>) -> String {
    let tr = lumi_i18n::global();
    let Some(path) = path else { return tr.tr("shell.toolbar.only") };
    let reg = ActionRegistry::global(cx);
    let mut parts = Vec::new();
    let mut prefix = String::new();
    for seg in path.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(seg);
        parts.push(reg.menu_title(&prefix, tr));
    }
    parts.join(" ▸ ")
}

/// 아이콘 없는 명령의 도구 모음 글자(줄임표 `...` 떼고 [`LABEL_MAX_CHARS`]자, 넘치면 `…`). 툴팁에는 전체 이름.
pub fn short_label(title: &str) -> String {
    let t = title.trim().trim_end_matches(['.', '…']).trim_end();
    if t.chars().count() <= LABEL_MAX_CHARS {
        t.to_string()
    } else {
        let mut s: String = t.chars().take(LABEL_MAX_CHARS - 1).collect();
        s.push('…');
        s
    }
}

/// 명령의 지금 단축키 키캡(초점 자리 키 → 없으면 키맵 어디든 마지막 등록). 없으면 `None`.
pub fn keycap(id: &str, window: &gpui_kit::Window, cx: &App) -> Option<gpui_kit::AnyElement> {
    let reg = ActionRegistry::global(cx);
    let action = reg.get(id)?.action();
    let binding = window.highest_precedence_binding_for_action(action).or_else(|| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        keymap.bindings_for_action(action).last().cloned()
    })?;
    let stroke = gpui_kit::AsKeystroke::as_keystroke(binding.keystrokes().first()?).clone();
    Some(gpui_kit::component::menu::lumi_menu::keycaps(&stroke, cx))
}
