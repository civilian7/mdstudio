//! 설정 > 「단축키」 쪽(도구 > 단축키 설정... = 설정 대화상자를 이 쪽으로 연다, 원본 `LumiMD.Shortcuts` 의 앱 단축키 표 +
//! `Settings.Ui` 「앱 단축키」 섹션). 2026-11-07: 독립 대화상자에서 설정 대화상자의 한 쪽으로 옮겼다(도움말 > 단축키 목록 대신이기도
//! 하다 — 모든 명령의 키를 한눈에 훑고 찾고 정렬한다).
//!
//! 설계는 SQLStudio 단축키 설정(`apps/sql-studio/src/keymap/dialog.rs`)과 같은 규칙이다. 엔진은 셸 `lumi_shell::keymap`
//! (재정의·검사·겹침·예약 키·3키 상한) 그대로이고 이 파일은 그 함수만 부른다. `keymap.toml` 형식도 그대로다.
//!
//! **배치**(설정 틀 오른쪽 패널을 꽉 채운다 — 패널 자체는 스크롤하지 않고 목록만 스크롤한다, 이중 스크롤 없음):
//! - 도구 줄: 찾기 칸(명령 이름·ID·메뉴·키, 낱말 모두) · 범주 ▾ · 정렬 ▾ · 「키 있는 것만」 토글.
//! - 머리 줄 + **가상화 목록**(`uniform_list` = 보이는 줄만 그린다, 공용 세로 스크롤바): 명령 · 메뉴 경로 · 단축키(바꾼 것은 ●) · 겹침(⚠).
//! - 고른 명령: 지금·기본 키, [키 지정](녹화: `App::intercept_keystrokes` 로 앱 단축키보다 먼저 받는다, Esc = 녹화 취소,
//!   예약 키는 까닭을 보이고 거부) → [바꾸기]·[추가](겹치면 확인 뒤 그 명령에서 뺀다), [키 지우기]·[기본값으로].
//! - 상태 줄: 알림(또는 개수) · [모두 기본값으로](확인) · [편집기 배치...](위에 겹쳐 연다).
//!
//! **키**: 공용 목록 키(`list.*`) — ↑↓·PgUp/PgDn·Home/End 고르기, Enter·두 번 누르기 = 키 지정, Delete = 키 지우기(확인),
//! Ctrl+C = 명령 ID 복사. 목록에서 글자를 치면 찾기 칸으로 간다(타자 찾기 대신). Esc 는 대화상자 [취소]로 간다.
//!
//! **찾기**: 입력이 멈춘 뒤([`DEBOUNCE`]) 배경 스레드에서 거른다(목록 사본 `Arc`, 세대 번호로 늦은 결과는 버림). 범주·정렬·토글은 바로.
//!
//! **저장**: 단축키는 바꾸는 즉시 적용·`keymap.toml` 에 쓴다(원자적 쓰기) — 설정 대화상자의 [저장]·[취소] 틀 밖이다(쪽 안 한 줄로 알림).
//! 메뉴 키캡·툴팁도 바로 바뀐다. 원본 「편집기 글쇠 배치」는 `editor_keys`·`keymap_presets`(아래 [편집기 배치...] 단추·명령 팔레트).

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::Button,
    h_flex,
    input::{InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::ActionRegistry;
use lumi_shell::chrome::{self, EmptyState};
use lumi_shell::dialog_kit;
use lumi_shell::keymap::{self as km, Assign, KeymapOverrides, Reserved};
use lumi_shell::list_keys as lk;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

const HEADER: &str = "# MDStudio 단축키 재정의(도구 > 단축키 설정...). 앱이 고쳐 씁니다.\n\
# 명령 ID = [키, ...]. 키는 GPUI 표기(ctrl-alt-k), 빈 목록은 키 없음. 적지 않은 명령은 기본 키입니다.\n\n";
const HEADER_EN: &str = "# MDStudio shortcut overrides (Tools > Keyboard Shortcuts...). Rewritten by the app.\n\
# command ID = [key, ...]. Keys use GPUI notation (ctrl-alt-k); an empty list means no key.\n\n";

/// 찾기 칸 입력이 멈춘 뒤 거르기까지.
pub(crate) const DEBOUNCE: Duration = Duration::from_millis(120);

/// 파일 글(머리 주석 + `[bindings]`).
pub(crate) fn file_text(ov: &KeymapOverrides) -> String {
    let header = if lumi_i18n::global().locale() == "en" { HEADER_EN } else { HEADER };
    let body = toml_edit::ser::to_string_pretty(ov).unwrap_or_default();
    let body = if ov.is_empty() { "[bindings]\n".to_string() } else { body };
    format!("{header}{body}")
}

/// 재정의를 적용하고 `keymap.toml` 에 쓴다. 읽지 못하던 파일이면 처음 쓸 때 `.bak` 으로 옮겨 둔다.
pub(crate) fn save_and_apply(cx: &mut App, ov: KeymapOverrides) -> Result<(), String> {
    km::apply_overrides(cx, ov.clone());
    let path = crate::ext::keymap_file::path(cx);
    if path.exists() && crate::ext::keymap_file::read_file(&path).is_err() {
        let _ = std::fs::rename(&path, path.with_extension("toml.bak"));
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    lumi_atomic::atomic_write(&path, file_text(&ov).as_bytes()).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    Muted,
    Warning,
    Danger,
    Success,
}

/// 정렬.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Sort {
    /// 등록(메뉴) 순서.
    #[default]
    Menu,
    /// 명령 이름 가나다순.
    Name,
    /// 키 있는 것 먼저(그다음 이름순).
    KeyedFirst,
}

impl Sort {
    const ALL: [Sort; 3] = [Sort::Menu, Sort::Name, Sort::KeyedFirst];
    fn title(self) -> String {
        match self {
            Sort::Menu => t!("mdkm.sort.menu"),
            Sort::Name => t!("mdkm.sort.name"),
            Sort::KeyedFirst => t!("mdkm.sort.keyed"),
        }
    }
}

/// 목록 한 줄(배경 거르기로 넘기므로 `Send`).
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub id: SharedString,
    pub title: String,
    /// 범주(메뉴 막대 첫 마디 ID, 또는 `popup`·`editor`·`other`).
    pub category: String,
    pub keys: String,
    pub key_list: Vec<String>,
    pub defaults: String,
    pub modified: bool,
    /// 같은 문맥에서 같은 키를 쓰는 다른 명령(엔진 `find_conflicts`).
    pub conflicts: Vec<SharedString>,
    /// 찾기 대상(소문자): 이름·ID·메뉴·키(GPUI 표기와 보이는 표기).
    hay: String,
    /// 이름 정렬 키(소문자).
    sort_key: String,
}

fn menu_text(reg: &ActionRegistry, spec: &lumi_shell::ActionSpec) -> String {
    let tr = lumi_i18n::global();
    match spec.menu_placement() {
        Some(m) => {
            let parts: Vec<&str> = m.path.split('/').collect();
            (1..=parts.len()).map(|n| reg.menu_title(&parts[..n].join("/"), tr)).collect::<Vec<_>>().join(" > ")
        }
        None if !spec.popup_placements().is_empty() => t!("mdkm.popup_only"),
        // 편집기 글쇠(7차 C, `editor_keys`) — 메뉴 밖, 편집기 안에서만 듣는다
        None if spec.id().starts_with("editor.") => t!("mdkm.editor_keys"),
        None => String::new(),
    }
}

/// 범주 ID(메뉴 막대 첫 마디) — 메뉴 밖이면 `popup`·`editor`·`other`.
fn category_of(spec: &lumi_shell::ActionSpec) -> String {
    match spec.menu_placement() {
        Some(m) => m.path.split('/').next().unwrap_or("").to_string(),
        None if !spec.popup_placements().is_empty() => "popup".into(),
        None if spec.id().starts_with("editor.") => "editor".into(),
        None => "other".into(),
    }
}

fn category_title(reg: &ActionRegistry, cat: &str) -> String {
    match cat {
        "popup" => t!("mdkm.popup_only"),
        "editor" => t!("mdkm.editor_keys"),
        "other" => t!("mdkm.cat.other"),
        c => reg.menu_title(c, lumi_i18n::global()),
    }
}

fn join_keys(keys: &[String]) -> String {
    keys.iter().map(|k| km::display(k)).collect::<Vec<_>>().join(", ")
}

/// 키의 첫 타(겹침 후보 묶기용, 표준 표기).
fn first_stroke(key: &str) -> String {
    let s = key.split_whitespace().next().unwrap_or(key);
    km::normalize(s).unwrap_or_else(|| s.to_string())
}

/// 목록에 보일 모든 명령(메뉴 동적 칸은 뺀다). 겹침은 첫 타가 같은 명령이 둘 이상인 키만 엔진에 묻는다(전수 O(n²) 를 피한다).
pub(crate) fn build_rows(cx: &App) -> Vec<Row> {
    let reg = ActionRegistry::global(cx);
    let ov = km::current_overrides(cx);
    let tr = lumi_i18n::global();
    let specs: Vec<&lumi_shell::ActionSpec> = reg.specs().iter().filter(|s| !(s.dynamic_title(cx).is_some() && !s.in_palette()) && !crate::menu_layout::is_dead_command(s.id())).collect();
    let keys: Vec<Vec<String>> = specs.iter().map(|s| km::effective_keystrokes(s, &ov)).collect();
    let mut first: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for ks in &keys {
        let mut seen: Vec<String> = Vec::new();
        for k in ks {
            let f = first_stroke(k);
            if !seen.contains(&f) {
                *first.entry(f.clone()).or_default() += 1;
                seen.push(f);
            }
        }
    }
    specs
        .iter()
        .zip(keys)
        .map(|(s, key_list)| {
            let mut conflicts: Vec<SharedString> = Vec::new();
            for k in &key_list {
                if first.get(&first_stroke(k)).copied().unwrap_or(0) < 2 {
                    continue;
                }
                for c in km::find_conflicts(reg, &ov, s.id(), k) {
                    if !conflicts.contains(&c.id) {
                        conflicts.push(c.id);
                    }
                }
            }
            let title = s.dynamic_palette_title(cx).flatten().unwrap_or_else(|| reg.title(s.id(), tr));
            let menu = menu_text(reg, s);
            let keys = join_keys(&key_list);
            let hay = format!("{}\n{}\n{}\n{}\n{}", title, s.id(), menu, keys, key_list.join(" ")).to_lowercase();
            Row {
                id: s.id().clone(),
                sort_key: title.to_lowercase(),
                title,
                category: category_of(s),
                keys,
                defaults: join_keys(&km::default_keystrokes(s)),
                modified: ov.get(s.id()).is_some(),
                key_list,
                conflicts,
                hay,
            }
        })
        .collect()
}

/// 거르기 조건.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Query {
    pub text: String,
    pub category: Option<String>,
    pub keyed_only: bool,
    pub sort: Sort,
}

/// 보일 줄(`rows` 번호). 찾을 말은 공백으로 나눈 낱말이 모두 들어야 한다. 툴킷 독립(배경 스레드에서 돈다).
pub(crate) fn filter_rows(rows: &[Row], q: &Query) -> Vec<usize> {
    let words: Vec<String> = q.text.split_whitespace().map(str::to_lowercase).collect();
    let mut out: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            let r = &rows[i];
            (!q.keyed_only || !r.key_list.is_empty())
                && q.category.as_ref().is_none_or(|c| &r.category == c)
                && words.iter().all(|w| r.hay.contains(w.as_str()))
        })
        .collect();
    match q.sort {
        Sort::Menu => {}
        Sort::Name => out.sort_by(|&a, &b| rows[a].sort_key.cmp(&rows[b].sort_key).then(a.cmp(&b))),
        Sort::KeyedFirst => out.sort_by(|&a, &b| {
            rows[a].key_list.is_empty().cmp(&rows[b].key_list.is_empty()).then(rows[a].sort_key.cmp(&rows[b].sort_key)).then(a.cmp(&b))
        }),
    }
    out
}

pub(crate) fn reserved_text(r: Reserved) -> String {
    match r {
        Reserved::ModifierOnly => t!("mdkm.reserved.modifier"),
        Reserved::Editing => t!("mdkm.reserved.editing"),
        Reserved::Clipboard => t!("mdkm.reserved.clipboard"),
        Reserved::System => t!("mdkm.reserved.system"),
        Reserved::MenuAccess(c) => t!("mdkm.reserved.menu", key = c.to_string()),
        Reserved::TooManyKeys => t!("mdkm.reserved.toomany"),
    }
}

pub(crate) struct KeymapPage {
    search: Entity<InputState>,
    /// 모든 줄(키맵·언어가 바뀌면 다시 만든다).
    all: Arc<Vec<Row>>,
    built_for: Option<(KeymapOverrides, String)>,
    /// 보이는 줄(`all` 번호).
    visible: Vec<usize>,
    query: Query,
    filter_gen: u64,
    _filter_task: Option<Task<()>>,
    selected: Option<SharedString>,
    recording: bool,
    captured: Option<String>,
    message: Option<(Tone, String)>,
    list_focus: FocusHandle,
    record_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    _subs: Vec<Subscription>,
}

/// 설정 「단축키」 쪽을 만든다(설정 대화상자가 처음 이 쪽을 보일 때).
pub(crate) fn new_page(window: &mut Window, cx: &mut App) -> Entity<KeymapPage> {
    let view = cx.new(|cx| KeymapPage::new(window, cx));
    #[cfg(test)]
    cx.set_global(KeymapPageHandle(view.downgrade()));
    view
}

/// 시험용: 지금 설정 「단축키」 쪽.
#[cfg(test)]
pub(crate) struct KeymapPageHandle(pub WeakEntity<KeymapPage>);
#[cfg(test)]
impl Global for KeymapPageHandle {}

impl KeymapPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = lumi_shell::search_input_state(t!("mdkm.search"), window, cx);
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        lumi_shell::relocalize::track_placeholder(&search, "mdkm.search", window, cx);
        let mut subs = vec![cx.subscribe(&search, |this: &mut Self, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.schedule_filter(cx);
            }
        })];
        let weak = cx.weak_entity();
        subs.push(cx.intercept_keystrokes(move |ev, window, cx| {
            let Some(this) = weak.upgrade() else { return };
            let (recording, focused) = {
                let p = this.read(cx);
                (p.recording, p.record_focus.is_focused(window))
            };
            if !recording {
                return;
            }
            // 녹화 칸이 초점을 잃었으면(쪽을 옮김·대화상자 닫힘·다른 대화상자) 녹화를 풀고 키는 원래대로 보낸다
            if !focused {
                this.update(cx, |p, cx| p.cancel_recording(cx));
                return;
            }
            cx.stop_propagation();
            let ks = ev.keystroke.clone();
            this.update(cx, |d, cx| d.capture(ks, window, cx));
        }));
        let mut page = Self {
            search,
            all: Arc::new(Vec::new()),
            built_for: None,
            visible: Vec::new(),
            query: Query::default(),
            filter_gen: 0,
            _filter_task: None,
            selected: None,
            recording: false,
            captured: None,
            message: None,
            list_focus: cx.focus_handle(),
            record_focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::default(),
            _subs: subs,
        };
        page.rebuild_if_needed(cx);
        page
    }

    /// 키맵·언어가 바뀌었으면 줄을 다시 만들고 바로 거른다(편집기 배치 대화상자·파일 다시 불러오기 뒤에도 따라온다).
    fn rebuild_if_needed(&mut self, cx: &mut Context<Self>) {
        let key = (km::current_overrides(cx), lumi_i18n::global().locale().to_string());
        if self.built_for.as_ref() == Some(&key) {
            return;
        }
        self.all = Arc::new(build_rows(cx));
        self.built_for = Some(key);
        self.refilter_now(cx);
    }

    /// 지금 조건으로 바로 거른다(범주·정렬·토글·다시 만들기). 기다리던 배경 거르기는 버린다.
    fn refilter_now(&mut self, cx: &mut Context<Self>) {
        self.filter_gen += 1;
        self._filter_task = None;
        self.query.text = self.search.read(cx).value().to_string();
        let visible = filter_rows(&self.all, &self.query);
        self.set_visible(visible, cx);
    }

    /// 찾기 칸이 바뀜: 멈춘 뒤 배경에서 거른다.
    fn schedule_filter(&mut self, cx: &mut Context<Self>) {
        self.filter_gen += 1;
        let generation = self.filter_gen;
        let mut q = self.query.clone();
        q.text = self.search.read(cx).value().to_string();
        let rows = self.all.clone();
        self._filter_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let text = q.text.clone();
            let visible = cx.background_executor().spawn(async move { filter_rows(&rows, &q) }).await;
            let _ = this.update(cx, |p, cx| {
                if p.filter_gen == generation {
                    p.query.text = text;
                    p.set_visible(visible, cx);
                    p.scroll.scroll_to_item(0, ScrollStrategy::Top);
                }
            });
        }));
    }

    fn set_visible(&mut self, visible: Vec<usize>, cx: &mut Context<Self>) {
        self.visible = visible;
        if !self.recording && self.selected_ix().is_none() {
            self.selected = self.visible.first().map(|&i| self.all[i].id.clone());
            self.captured = None;
        }
        cx.notify();
    }

    fn selected_ix(&self) -> Option<usize> {
        let id = self.selected.as_ref()?;
        self.visible.iter().position(|&i| &self.all[i].id == id)
    }

    fn selected_row(&self) -> Option<&Row> {
        let id = self.selected.as_ref()?;
        self.all.iter().find(|r| &r.id == id)
    }

    pub(crate) fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        self.selected = Some(id.to_string().into());
        self.recording = false;
        self.captured = None;
        self.message = None;
        if let Some(ix) = self.selected_ix() {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// 찾기 칸에 `id` 를 넣고 그 명령을 고른다(매크로 관리 [단축키...]).
    pub(crate) fn search_and_select(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value(id.to_string(), window, cx));
        self.refilter_now(cx);
        self.select(id, cx);
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(ix) = lk::step_index(self.selected_ix(), self.visible.len(), delta) {
            let id = self.all[self.visible[ix]].id.clone();
            self.select(&id, cx);
        }
    }

    fn page_rows(&self, cx: &App) -> isize {
        let viewport = self.scroll.0.borrow().base_handle.bounds().size.height;
        lk::page_step(viewport, layout::row_h(cx)) as isize
    }

    fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_none() {
            return;
        }
        self.recording = true;
        self.captured = None;
        self.message = None;
        self.record_focus.focus(window, cx);
        cx.notify();
    }

    fn stop_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = false;
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    /// 녹화를 풀기만 한다(쪽을 옮길 때·초점을 잃었을 때).
    pub(crate) fn cancel_recording(&mut self, cx: &mut Context<Self>) {
        if self.recording {
            self.recording = false;
            cx.notify();
        }
    }

    fn capture(&mut self, ks: Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        let m = &ks.modifiers;
        let bare = !(m.control || m.alt || m.platform || m.shift || m.function);
        if ks.key == "escape" && bare {
            self.message = None;
            return self.stop_recording(window, cx);
        }
        let menu_keys = km::menu_access_keys(cx);
        if km::reserved(&ks, &menu_keys) == Some(Reserved::ModifierOnly) {
            // 녹화는 계속한다(다음에 올 본 키를 기다린다) — 안내만 보인다
            self.message = Some((Tone::Muted, reserved_text(Reserved::ModifierOnly)));
            cx.notify();
            return;
        }
        self.stop_recording(window, cx);
        if let Some(r) = km::reserved(&ks, &menu_keys) {
            self.captured = None;
            self.message = Some((Tone::Danger, t!("mdkm.refused", key = km::display(&ks.unparse()), reason = reserved_text(r))));
            return;
        }
        let key = ks.unparse();
        self.message = Some(self.conflict_note(&key, cx));
        self.captured = Some(key);
        cx.notify();
    }

    fn conflict_names(ids: &[SharedString], cx: &App) -> String {
        let reg = ActionRegistry::global(cx);
        ids.iter()
            .map(|id| {
                let title = reg.title(id, lumi_i18n::global());
                let menu = reg.get(id).map(|s| menu_text(reg, s)).unwrap_or_default();
                if menu.is_empty() { format!("'{title}'") } else { format!("'{title}'({menu})") }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn conflict_ids(id: &str, key: &str, cx: &App) -> Vec<SharedString> {
        km::find_conflicts(ActionRegistry::global(cx), &km::current_overrides(cx), id, key).into_iter().map(|c| c.id).collect()
    }

    fn conflict_note(&self, key: &str, cx: &App) -> (Tone, String) {
        let Some(id) = &self.selected else { return (Tone::Muted, String::new()) };
        let conflicts = Self::conflict_ids(id, key, cx);
        if conflicts.is_empty() {
            (Tone::Muted, t!("mdkm.no_conflict"))
        } else {
            (Tone::Warning, t!("mdkm.conflict", key = km::display(key), names = Self::conflict_names(&conflicts, cx)))
        }
    }

    /// 녹화한 키를 건다. 겹치면 묻고(기본 = 취소) 교체하면 그 명령에서 뺀다.
    pub(crate) fn apply_captured(&mut self, how: Assign, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), Some(key)) = (self.selected.clone(), self.captured.clone()) else { return };
        let conflicts = Self::conflict_ids(&id, &key, cx);
        if conflicts.is_empty() {
            return self.assign(&id, &key, how, cx);
        }
        let (shown_key, names) = (km::display(&key), Self::conflict_names(&conflicts, cx));
        let weak = cx.weak_entity();
        // 표준 파괴 확인(처음 초점 = 취소, Enter 로는 실행하지 않는다, 2단계 확인 — docs/32 'P1 안전', 2026-11-24)
        lumi_shell::confirm::open_destructive(
            "HelpKeymap",
            window,
            cx,
            move |alert, _, _| alert.title(t!("mdkm.confirm.title")).description(t!("mdkm.confirm.message", key = shown_key.clone(), names = names.clone())),
            || t!("common.ok").into(),
            move |_, cx| {
                let _ = weak.update(cx, |d, cx| d.assign(&id, &key, how, cx));
            },
        );
    }

    fn assign(&mut self, id: &str, key: &str, how: Assign, cx: &mut Context<Self>) {
        let mut ov = km::current_overrides(cx);
        let menu_keys = km::menu_access_keys(cx);
        match km::assign(ActionRegistry::global(cx), &mut ov, id, key, how, true, &menu_keys) {
            Ok(()) => {
                self.captured = None;
                self.message = Some((Tone::Success, t!("mdkm.assigned", key = km::display(key))));
                self.save(ov, cx);
            }
            Err(km::AssignError::Reserved(r)) => self.message = Some((Tone::Danger, reserved_text(r))),
            Err(e) => self.message = Some((Tone::Danger, format!("{e:?}"))),
        }
        cx.notify();
    }

    fn save(&mut self, ov: KeymapOverrides, cx: &mut Context<Self>) {
        if let Err(e) = save_and_apply(cx, ov) {
            log::warn!("단축키 파일을 쓰지 못했다: {e}");
            self.message = Some((Tone::Danger, t!("mdkm.save_failed", error = e)));
        }
        self.rebuild_if_needed(cx);
        cx.notify();
    }

    fn clear_keys(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        let mut ov = km::current_overrides(cx);
        km::set_keys(ActionRegistry::global(cx), &mut ov, &id, Vec::new());
        self.captured = None;
        self.message = Some((Tone::Success, t!("mdkm.cleared")));
        self.save(ov, cx);
    }

    /// Delete(목록): 고른 명령의 키를 지울지 묻는다(기본 = 취소).
    fn ask_clear_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row().cloned() else { return };
        if row.key_list.is_empty() {
            return;
        }
        let weak = cx.weak_entity();
        lumi_shell::confirm::open_destructive(
            "HelpKeymap",
            window,
            cx,
            move |alert, _, _| alert.title(t!("mdkm.clear_confirm.title")).description(t!("mdkm.clear_confirm.message", command = row.title.clone(), keys = row.keys.clone())),
            || t!("common.ok").into(),
            move |_, cx| {
                let _ = weak.update(cx, |d, cx| d.clear_keys(cx));
            },
        );
    }

    fn reset_selected(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        let mut ov = km::current_overrides(cx);
        if !km::reset_to_default(ActionRegistry::global(cx), &mut ov, &id) {
            return;
        }
        self.captured = None;
        self.message = Some((Tone::Success, t!("mdkm.reset_done")));
        self.save(ov, cx);
    }

    fn reset_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        let count = km::current_overrides(cx).bindings.len();
        lumi_shell::confirm::open_destructive(
            "HelpKeymap",
            window,
            cx,
            move |alert, _, _| alert.title(t!("mdkm.reset_all.title")).description(t!("mdkm.reset_all.message", count = count as i64)),
            || t!("common.ok").into(),
            move |_, cx| {
                let _ = weak.update(cx, |d, cx| {
                    d.captured = None;
                    d.message = Some((Tone::Success, t!("mdkm.reset_all.done")));
                    d.save(KeymapOverrides::default(), cx);
                });
            },
        );
    }

    fn copy_id(&mut self, _: &lk::Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone() {
            cx.write_to_clipboard(ClipboardItem::new_string(id.to_string()));
        }
    }

    /// 목록 초점에서 친 글자는 찾기 칸으로 보낸다(타자 찾기 대신 — 찾기 칸 하나로 거른다).
    fn on_list_key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        let Some(ch) = e.keystroke.key_char.as_deref() else { return };
        if ch.is_empty() || ch.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return;
        }
        let text = format!("{}{ch}", self.search.read(cx).value());
        self.search.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.focus(window, cx);
        });
        self.schedule_filter(cx);
        cx.stop_propagation();
    }

    fn list_actions<E: InteractiveElement>(&self, el: E, cx: &mut Context<Self>) -> E {
        el.on_action(cx.listener(|this, _: &lk::SelectPrev, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectNext, window, cx| {
                // 찾기 칸 ↓ = 목록으로
                if lk::from_search(&this.search.read(cx).focus_handle(cx), window) {
                    this.list_focus.focus(window, cx);
                    if this.selected_ix().is_some() {
                        return cx.notify();
                    }
                }
                this.move_selection(1, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::PageUp, _, cx| {
                let p = this.page_rows(cx);
                this.move_selection(-p, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::PageDown, _, cx| {
                let p = this.page_rows(cx);
                this.move_selection(p, cx)
            }))
            .on_action(cx.listener(|this, _: &lk::SelectFirst, _, cx| this.move_selection(isize::MIN / 2, cx)))
            .on_action(cx.listener(|this, _: &lk::SelectLast, _, cx| this.move_selection(isize::MAX / 2, cx)))
            .on_action(cx.listener(|this, _: &lk::Activate, window, cx| {
                // 찾기 칸 Enter = 목록으로(곧바로 거르고), 목록 Enter = 키 지정
                if lk::from_search(&this.search.read(cx).focus_handle(cx), window) {
                    this.refilter_now(cx);
                    this.list_focus.focus(window, cx);
                } else {
                    this.start_recording(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &lk::Delete, window, cx| this.ask_clear_keys(window, cx)))
            .on_action(cx.listener(Self::copy_id))
            .on_action(cx.listener(|this, _: &lk::FocusSearch, window, cx| this.search.update(cx, |s, cx| s.focus(window, cx))))
    }

    fn tone_color(tone: Tone, cx: &App) -> Hsla {
        let theme = cx.theme();
        match tone {
            Tone::Muted => theme.muted_foreground,
            Tone::Warning => theme.warning,
            Tone::Danger => theme.danger,
            Tone::Success => theme.success,
        }
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let (fg, muted, hover, accent, warn) = (theme.foreground, theme.muted_foreground, theme.list_hover, theme.primary, theme.warning);
        let row_h = layout::row_h(cx);
        let focused = self.list_focus.is_focused(window);
        let sel = self.selected_ix();
        // 명령 열이 남는 폭을 쓴다(메뉴 열 없음 — 설정 창 폭에서는 고정 폭 합이 넘쳐 충돌 표시 열이 테두리 밖으로 밀렸다)
        let (keys_w, mark_w) = (lk::col_w(170., cx), lk::col_w(24., cx));
        range
            .filter_map(|ix| {
                let r = self.all.get(*self.visible.get(ix)?)?.clone();
                let selected = sel == Some(ix);
                let id = r.id.clone();
                let tip = (!r.conflicts.is_empty()).then(|| t!("mdkm.conflict_tip", names = Self::conflict_names(&r.conflicts, cx)));
                Some(
                    h_flex()
                        .id(("mdkm-row", ix))
                        .debug_selector(move || format!("mdkm-row-{ix}"))
                        .w_full()
                        .min_w_0()
                        .h(row_h)
                        .px(layout::row_pad_x(cx))
                        .gap(layout::gap_md(cx))
                        .items_center()
                        .text_ui()
                        .when_some(chrome::row_bg(selected, focused, cx), |el, bg| el.bg(bg))
                        .when(!selected, |el| el.hover(move |s| s.bg(hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                this.list_focus.focus(window, cx);
                                this.select(&id, cx);
                                if ev.click_count == 2 {
                                    this.start_recording(window, cx);
                                }
                            }),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_color(fg).child(r.title.clone()))
                        .child(
                            h_flex()
                                .w(keys_w)
                                .flex_none()
                                .min_w_0()
                                .gap_1()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .when(r.modified, |el| el.child(div().flex_none().text_color(accent).child("●")))
                                .when(r.key_list.is_empty(), |el| el.child(div().text_color(muted).child("—")))
                                .children(r.key_list.iter().enumerate().flat_map(|(i, k)| {
                                    let sep = (i > 0).then(|| div().text_color(muted).child(",").into_any_element());
                                    sep.into_iter().chain(std::iter::once(km::keycaps_element(k, cx)))
                                })),
                        )
                        .child(
                            div()
                                .id(("mdkm-conflict", ix))
                                .w(mark_w)
                                .flex_none()
                                .flex()
                                .justify_center()
                                .when_some(tip, |el, tip| {
                                    el.debug_selector(move || format!("mdkm-conflict-{ix}"))
                                        .child(chrome::icon(Lucide::TriangleAlert, IconSize::Small, cx).text_color(warn))
                                        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                                }),
                        )
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// 시험용: 보이는 줄의 명령 ID(차례대로).
    #[cfg(test)]
    pub(crate) fn visible_ids(&self) -> Vec<String> {
        self.visible.iter().map(|&i| self.all[i].id.to_string()).collect()
    }

    /// 시험용: 모든 줄 수.
    #[cfg(test)]
    pub(crate) fn total(&self) -> usize {
        self.all.len()
    }

    /// 시험용: 찾기 칸 글을 넣고 곧바로 거른다(배경 거르기를 기다리지 않는다).
    #[cfg(test)]
    pub(crate) fn set_query_now(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        self.refilter_now(cx);
    }

    /// 시험용: 범주·정렬·토글.
    #[cfg(test)]
    pub(crate) fn set_options_for_test(&mut self, category: Option<&str>, sort: Sort, keyed_only: bool, cx: &mut Context<Self>) {
        self.query.category = category.map(str::to_string);
        self.query.sort = sort;
        self.query.keyed_only = keyed_only;
        self.refilter_now(cx);
    }

    /// 시험용: [모두 기본값으로](확인 대화상자를 연다).
    #[cfg(test)]
    pub(crate) fn reset_all_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_all(window, cx);
    }

    /// 시험용: 키 한 타를 녹화기에 넣는다.
    #[cfg(test)]
    pub(crate) fn capture_for_test(&mut self, ks: Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        self.capture(ks, window, cx);
    }

    /// 시험용: 상태 줄 글.
    #[cfg(test)]
    pub(crate) fn message_for_test(&self) -> Option<String> {
        self.message.as_ref().map(|(_, m)| m.clone())
    }

    /// 시험용: 녹화 중인가.
    #[cfg(test)]
    pub(crate) fn is_recording(&self) -> bool {
        self.recording
    }

    /// 시험용: 고른 명령.
    #[cfg(test)]
    pub(crate) fn selected_id(&self) -> Option<String> {
        self.selected.as_ref().map(|s| s.to_string())
    }

    /// 시험용: 목록 스크롤 손잡이.
    #[cfg(test)]
    pub(crate) fn list_scroll(&self) -> UniformListScrollHandle {
        self.scroll.clone()
    }

    /// 시험용: 찾기 칸 초점.
    #[cfg(test)]
    pub(crate) fn search_focus(&self, cx: &App) -> FocusHandle {
        self.search.read(cx).focus_handle(cx)
    }
}

impl Render for KeymapPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.rebuild_if_needed(cx);
        let reg = ActionRegistry::global(cx);
        let theme = cx.theme();
        let (fg, muted, border, accent) = (theme.foreground, theme.muted_foreground, theme.border, theme.primary);
        let row_h = layout::row_h(cx);
        let gap = dialog_kit::row_gap(cx);
        let modified_count = km::current_overrides(cx).bindings.len();

        // ── 도구 줄: 찾기 · 범주 ▾ · 정렬 ▾ · 키 있는 것만 ──
        let mut cats: Vec<String> = Vec::new();
        for r in self.all.iter() {
            if !cats.contains(&r.category) {
                cats.push(r.category.clone());
            }
        }
        let cat_label = match &self.query.category {
            Some(c) => category_title(reg, c),
            None => t!("mdkm.cat.all"),
        };
        let weak = cx.weak_entity();
        let cat_items: Vec<(Option<String>, String)> =
            std::iter::once((None, t!("mdkm.cat.all"))).chain(cats.iter().map(|c| (Some(c.clone()), category_title(reg, c)))).collect();
        let current_cat = self.query.category.clone();
        let cat_chip = chrome::chip("mdkm-category")
            .outline()
            .dropdown(true)
            .icon(Lucide::ListFilter)
            .label(cat_label)
            .selected(current_cat.is_some())
            .debug_selector("mdkm-category")
            .build(cx)
            .dropdown_menu({
                let weak = weak.clone();
                move |mut m, _, _| {
                    for (c, title) in cat_items.clone() {
                        let w = weak.clone();
                        let checked = c == current_cat;
                        m = m.item(PopupMenuItem::new(title).checked(checked).on_click(move |_, _, cx| {
                            let c = c.clone();
                            let _ = w.update(cx, |p, cx| {
                                p.query.category = c;
                                p.refilter_now(cx);
                            });
                        }));
                    }
                    m
                }
            });
        let sort_now = self.query.sort;
        let sort_chip = chrome::chip("mdkm-sort")
            .outline()
            .dropdown(true)
            .icon(Lucide::ArrowUpDown)
            .label(sort_now.title())
            .debug_selector("mdkm-sort")
            .build(cx)
            .dropdown_menu({
                let weak = weak.clone();
                move |mut m, _, _| {
                    for s in Sort::ALL {
                        let w = weak.clone();
                        m = m.item(PopupMenuItem::new(s.title()).checked(s == sort_now).on_click(move |_, _, cx| {
                            let _ = w.update(cx, |p, cx| {
                                p.query.sort = s;
                                p.refilter_now(cx);
                            });
                        }));
                    }
                    m
                }
            });
        let keyed_chip = chrome::chip("mdkm-keyed")
            .outline()
            .icon(Lucide::Keyboard)
            .label(t!("mdkm.keyed_only"))
            .selected(self.query.keyed_only)
            .debug_selector("mdkm-keyed")
            .build(cx)
            .on_click(cx.listener(|p, _, _, cx| {
                p.query.keyed_only = !p.query.keyed_only;
                p.refilter_now(cx);
            }));
        let toolbar = h_flex()
            .flex_none()
            .w_full()
            .min_w_0()
            .gap(layout::gap_sm(cx))
            .items_center()
            .child(div().flex_1().min_w_0().child(lumi_shell::SearchInput::new("mdkm-search", &self.search).drives_list()))
            .child(cat_chip)
            .child(sort_chip)
            .child(keyed_chip);

        // ── 머리 줄 + 가상화 목록 ──
        // 명령 열이 남는 폭을 쓴다(메뉴 열 없음 — 설정 창 폭에서는 고정 폭 합이 넘쳐 충돌 표시 열이 테두리 밖으로 밀렸다)
        let (keys_w, mark_w) = (lk::col_w(170., cx), lk::col_w(24., cx));
        let header = h_flex()
            .flex_none()
            .w_full()
            .min_w_0()
            .h(row_h)
            .px(layout::row_pad_x(cx))
            .gap(layout::gap_md(cx))
            .items_center()
            .border_b_1()
            .border_color(border)
            .text_ui()
            .text_color(muted)
            .child(div().flex_1().min_w_0().truncate().child(t!("mdkm.col.command")))
            .child(div().w(keys_w).flex_none().truncate().child(t!("mdkm.col.keys")))
            .child(div().w(mark_w).flex_none().flex().justify_center().child(chrome::icon(Lucide::TriangleAlert, IconSize::Small, cx).text_color(muted)));
        let count = self.visible.len();
        let list_body = if count == 0 {
            div()
                .flex_1()
                .min_h_0()
                .child(EmptyState::new(t!("mdkm.empty")).icon(Lucide::SearchX).debug_selector("mdkm-empty"))
                .into_any_element()
        } else {
            div()
                .id("mdkm-list-wrap")
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(uniform_list("mdkm-rows", count, cx.processor(Self::render_rows)).track_scroll(&self.scroll).size_full())
                .vertical_scrollbar(&self.scroll)
                .into_any_element()
        };
        let list = v_flex()
            .id("mdkm-list")
            .debug_selector(|| "mdkm-list".into())
            .key_context(format!("MdKeymapList {}", lk::LIST_CONTEXT).as_str())
            .track_focus(&self.list_focus)
            .on_key_down(cx.listener(Self::on_list_key_down))
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .border_1()
            .border_color(border)
            .child(header)
            .child(list_body);

        // ── 고른 명령 ──
        let current = self.selected_row().cloned();
        let detail = current.map(|r| {
            // 현재 키는 목록 열에 이미 있다 — 여기서는 기본 키가 있을 때만 알려 준다(「없음」 잡음 제거)
            let defaults = r.defaults.clone();
            let recorder = div()
                .id("mdkm-recorder")
                .debug_selector(|| "mdkm-recorder".into())
                .track_focus(&self.record_focus)
                // 남는 폭을 쓴다(버튼들이 창 밖으로 밀려 잘리지 않게)
                .flex_1()
                .min_w(lk::col_w(64., cx))
                .h(layout::control_row_h(cx))
                .px_2()
                .flex()
                .items_center()
                .border_1()
                .rounded(cx.theme().radius)
                .border_color(if self.recording { accent } else { border })
                .child(match (&self.captured, self.recording) {
                    (_, true) => div().text_color(accent).child(t!("mdkm.recording")),
                    (Some(k), false) => div().text_color(fg).child(km::keycaps_element(k, cx)),
                    (None, false) => div().text_color(muted).child("—"),
                });
            let has_captured = self.captured.is_some();
            v_flex()
                .flex_none()
                .w_full()
                .min_w_0()
                .gap(layout::gap_sm(cx))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap_2()
                        .items_baseline()
                        .child(div().flex_none().max_w(relative(0.5)).truncate().text_color(fg).child(r.title.clone()))
                        .when(!defaults.is_empty(), |d| {
                            d.child(div().flex_1().min_w_0().truncate().text_small().text_color(muted).child(t!("mdkm.default_keys", defaults = defaults)))
                        }),
                )
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap_2()
                        .items_center()
                        .child(
                            Button::new("mdkm-record")
                                .small()
                                .outline()
                                .label(t!("mdkm.record"))
                                .disabled(self.recording)
                                .on_click(cx.listener(|d, _, window, cx| d.start_recording(window, cx))),
                        )
                        .child(recorder)
                        .child(
                            Button::new("mdkm-replace")
                                .small()
                                .outline()
                                .label(t!("mdkm.replace"))
                                .disabled(!has_captured)
                                .on_click(cx.listener(|d, _, window, cx| d.apply_captured(Assign::Replace, window, cx))),
                        )
                        .child(
                            Button::new("mdkm-add")
                                .small()
                                .outline()
                                .label(t!("mdkm.add"))
                                .disabled(!has_captured)
                                .on_click(cx.listener(|d, _, window, cx| d.apply_captured(Assign::Add, window, cx))),
                        )
                        .child(
                            Button::new("mdkm-clear")
                                .small()
                                .outline()
                                .label(t!("mdkm.clear"))
                                .disabled(r.keys.is_empty())
                                .on_click(cx.listener(|d, _, _, cx| d.clear_keys(cx))),
                        )
                        .child(
                            Button::new("mdkm-reset")
                                .small()
                                .outline()
                                .label(t!("mdkm.reset"))
                                .disabled(!r.modified)
                                .on_click(cx.listener(|d, _, _, cx| d.reset_selected(cx))),
                        ),
                )
        });

        // ── 상태 줄: 알림(없으면 개수·즉시 저장 안내) · 모두 기본값으로 · 편집기 배치 ──
        let (tone, text) = self.message.clone().unwrap_or_else(|| {
            let total = self.all.len() as i64;
            let mut s = if count as i64 == total { t!("mdkm.status_all", total = total) } else { t!("mdkm.status", shown = count as i64, total = total) };
            if modified_count > 0 {
                s.push_str(" · ");
                s.push_str(&t!("mdkm.status_changed", changed = modified_count as i64));
            }
            (Tone::Muted, s)
        });
        let status = h_flex()
            .flex_none()
            .w_full()
            .min_w_0()
            .gap(gap)
            .items_center()
            .child(
                div()
                    .id("mdkm-status")
                    .debug_selector(|| "mdkm-status".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_small()
                    .text_color(Self::tone_color(tone, cx))
                    .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(t!("mdkm.saved_now")).build(window, cx))
                    .child(text),
            )
            .child(
                Button::new("mdkm-reset-all")
                    .small()
                    .outline()
                    .label(t!("mdkm.reset_all.button"))
                    .disabled(modified_count == 0)
                    .on_click(cx.listener(|d, _, window, cx| d.reset_all(window, cx))),
            )
            // 원본 「글쇠 배치」 고르기(7차 C) — 설정 위에 겹쳐 연다(닫으면 이 쪽으로 돌아오고 목록이 따라 바뀐다)
            .child(
                Button::new("mdkm-presets")
                    .small()
                    .outline()
                    .label(match super::keymap_presets::current_title(cx) {
                        Some(name) => t!("mdkm.presets.button_named", name = name),
                        None => t!("mdkm.presets.button"),
                    })
                    .on_click(|_, window, cx| window.defer(cx, |window, cx| super::keymap_presets::open(window, cx))),
            );

        let root = v_flex()
            .id("mdkm-page")
            .debug_selector(|| "mdkm-page".into())
            // F1 = 단축키 도움말(설정 대화상자 안이라도 이 쪽이 더 안쪽 문맥)
            .key_context("HelpKeymap")
            .size_full()
            .min_w_0()
            .gap(gap)
            .text_ui()
            .child(toolbar)
            .child(list)
            .when_some(detail, |v, d| v.child(d))
            .child(status);
        self.list_actions(root, cx)
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn file_text_round_trips() {
        let mut ov = KeymapOverrides::default();
        ov.bindings.insert("format.bold".into(), vec!["ctrl-alt-b".into()]);
        ov.bindings.insert("help.manual".into(), Vec::new());
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("keymap.toml");
        std::fs::write(&p, file_text(&ov)).unwrap();
        assert_eq!(crate::ext::keymap_file::read_file(&p), Ok(ov));
        std::fs::write(&p, file_text(&KeymapOverrides::default())).unwrap();
        assert!(crate::ext::keymap_file::read_file(&p).unwrap().is_empty());
    }

    fn row(id: &str, title: &str, cat: &str, keys: &[&str]) -> Row {
        let key_list: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
        Row {
            id: id.to_string().into(),
            title: title.into(),
            category: cat.into(),
            keys: key_list.join(", "),
            defaults: String::new(),
            modified: false,
            conflicts: Vec::new(),
            hay: format!("{title}\n{id}\n{}", key_list.join(" ")).to_lowercase(),
            sort_key: title.to_lowercase(),
            key_list,
        }
    }

    /// 거르기: 낱말 모두·범주·키 있는 것만, 정렬 세 가지.
    #[test]
    fn filter_and_sort() {
        let rows = vec![
            row("format.bold", "굵게", "format", &["ctrl-b"]),
            row("file.open", "열기", "file", &["ctrl-o"]),
            row("file.close_all", "모두 닫기", "file", &[]),
            row("format.italic", "기울임꼴", "format", &["ctrl-i"]),
        ];
        let q = |text: &str, cat: Option<&str>, keyed: bool, sort: Sort| Query { text: text.into(), category: cat.map(Into::into), keyed_only: keyed, sort };
        assert_eq!(filter_rows(&rows, &q("", None, false, Sort::Menu)), vec![0, 1, 2, 3]);
        assert_eq!(filter_rows(&rows, &q("ctrl-b", None, false, Sort::Menu)), vec![0]);
        assert_eq!(filter_rows(&rows, &q("FILE 닫기", None, false, Sort::Menu)), vec![2], "낱말 모두, 대소문자 무시");
        assert_eq!(filter_rows(&rows, &q("", Some("file"), false, Sort::Menu)), vec![1, 2]);
        assert_eq!(filter_rows(&rows, &q("", Some("file"), true, Sort::Menu)), vec![1]);
        assert_eq!(filter_rows(&rows, &q("", None, false, Sort::Name)), vec![0, 3, 2, 1], "가나다순");
        assert_eq!(filter_rows(&rows, &q("", None, false, Sort::KeyedFirst)), vec![0, 3, 1, 2], "키 있는 것 먼저, 그다음 이름순");
    }
}
