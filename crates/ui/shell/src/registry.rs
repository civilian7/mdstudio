//! 액션 레지스트리: 사용자 명령의 단일 진입점.
//!
//! 명령 하나 = 안정된 ID(`view.toggle_explorer`) + GPUI 액션 + 문구 키(`action.<id>`) + 기본 단축키 + 메뉴 위치.
//! 메뉴, 단축키, 명령 팔레트가 모두 이 목록에서 만들어진다. 나중에 MCP 도구와 UI 시험도
//! ID로 명령을 열거하고 실행한다([`ActionRegistry::ids`], [`crate::dispatch`]).
//!
//! 실행 자체는 GPUI 액션 체계가 한다. 레지스트리는 액션의 원형(`Box<dyn Action>`)을 들고 있다가
//! 복제해 넘길 뿐이고, 처리기는 앱이 `cx.on_action`으로 단다.

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use gpui_kit::{
    Action, App, DummyKeyboardMapper, Global, KeyBinding, KeyBindingContextPredicate, Keystroke,
    Menu, MenuItem, SharedString,
};

/// 레지스트리 오류.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// 같은 ID가 이미 등록돼 있다.
    DuplicateId(String),
    /// ID 형식이 틀렸다(점으로 구분한 소문자 snake_case 마디, 2마디 이상).
    InvalidId(String),
    /// 등록되지 않은 ID.
    UnknownId(String),
    /// 단축키 문자열을 해석할 수 없다.
    InvalidKey { id: String, key: String },
    /// 키 문맥(context) 식을 해석할 수 없다.
    InvalidContext { id: String, context: String },
    /// 메뉴 경로가 등록되지 않았다([`ActionRegistry::add_menu`]를 먼저 부른다).
    UnknownMenu { id: String, menu: String },
    /// 같은 메뉴 경로가 이미 등록돼 있다.
    DuplicateMenu(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // 개발 오류(등록 코드의 잘못)라 영어 고정(docs/32 대화상자 11.5)
            Self::DuplicateId(id) => write!(f, "duplicate action ID: {id}"),
            Self::InvalidId(id) => write!(f, "invalid action ID: {id}"),
            Self::UnknownId(id) => write!(f, "unregistered action: {id}"),
            Self::InvalidKey { id, key } => write!(f, "cannot parse shortcut [{id}]: {key}"),
            Self::InvalidContext { id, context } => {
                write!(f, "cannot parse key context [{id}]: {context}")
            }
            Self::UnknownMenu { id, menu } => write!(f, "unregistered menu [{id}]: {menu}"),
            Self::DuplicateMenu(path) => write!(f, "duplicate menu path: {path}"),
        }
    }
}

impl std::error::Error for RegistryError {}

/// 기본 단축키 하나. `keystrokes`는 GPUI 표기(`ctrl-shift-p`, `secondary-q`, 두 타 `ctrl-k ctrl-s`)다.
/// `secondary`는 macOS에서 Cmd, 그 밖에서 Ctrl이다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySpec {
    pub keystrokes: String,
    /// 키 문맥 식(GPUI `KeyBindingContextPredicate`). `None`이면 어디서나.
    pub context: Option<String>,
}

/// 메뉴 안의 위치. `path`는 `/`로 구분한 메뉴 경로(`view`, `view/appearance`).
///
/// `order`의 백의 자리가 묶음이다. 묶음이 바뀌는 곳에 구분선이 들어간다(`110`과 `210` 사이).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuPlacement {
    pub path: String,
    pub order: u32,
}

/// 메뉴 항목의 체크 상태를 묻는 함수. 메뉴를 다시 만들 때마다 부른다.
pub type CheckedFn = Rc<dyn Fn(&App) -> bool>;

/// 명령을 지금 실행할 수 있는지 묻는 함수. 메뉴·팝업 메뉴를 만들 때 부른다(`false`면 흐리게).
pub type EnabledFn = Rc<dyn Fn(&App) -> bool>;

/// 실행 중에 바뀌는 메뉴 이름(예: 최근 파일). `None`이면 메뉴에서 뺀다.
pub type DynamicLabelFn = Rc<dyn Fn(&App) -> Option<String>>;

/// 팝업(문맥) 메뉴 항목 하나. [`ActionRegistry::popup_entries`]가 만든다.
pub enum PopupEntry {
    /// 묶음(`order`의 백의 자리)이 바뀌는 곳.
    Separator,
    Action {
        id: SharedString,
        title: String,
        action: Box<dyn Action>,
        checked: bool,
        disabled: bool,
    },
    /// 하위 메뉴([`ActionRegistry::add_popup_menu`]). 제목은 `menu.<경로>` 문구(접근 키 표시 포함).
    Submenu {
        path: String,
        title: String,
        entries: Vec<PopupEntry>,
    },
}

/// 등록할 명령 하나.
pub struct ActionSpec {
    id: SharedString,
    action: Box<dyn Action>,
    keys: Vec<KeySpec>,
    menu: Option<MenuPlacement>,
    /// 같은 명령을 더 놓을 메뉴 자리([`ActionRegistry::also_in_menu`]). 명령·단축키는 하나다.
    extra_menus: Vec<MenuPlacement>,
    /// 팝업 메뉴 묶음(`explorer.node` 등)과 그 안의 순서. 여러 곳에 놓을 수 있다.
    popups: Vec<MenuPlacement>,
    in_palette: bool,
    checked: Option<CheckedFn>,
    enabled: Option<EnabledFn>,
    /// 실행 중에 정하는 메뉴 이름([`Self::dynamic_label`]).
    dynamic_label: Option<DynamicLabelFn>,
    /// 메뉴 막대에 보일 조건([`ActionRegistry::set_menu_visible_when`]). 없으면 늘 보인다.
    menu_visible: Option<EnabledFn>,
    /// 팝업(문맥) 메뉴에 보일 조건([`ActionRegistry::set_popup_visible_when`]). 없으면 늘 보인다.
    popup_visible: Option<EnabledFn>,
    /// 팝업에서만 더 거는 켜짐 조건([`ActionRegistry::set_popup_enabled_when`], `enabled_when`과 AND). 없으면 그대로.
    popup_enabled: Option<EnabledFn>,
    /// 명령 팔레트 제목을 실행 중에 정한다([`Self::palette_title`]).
    palette_title: Option<DynamicLabelFn>,
    /// 메뉴 항목 왼쪽 아이콘(없으면 빈 자리).
    icon: Option<gpui_kit::assets::IconName>,
    /// 주 도구 모음 자리(묶음, 순서). 아이콘이 있어야 한다.
    toolbar: Option<(SharedString, u32)>,
    /// 주 도구 모음에서 이 묶음을 오른쪽 끝에 붙인다([`Self::toolbar_end`]). 등록 때 레지스트리 묶음 표에 옮긴다.
    toolbar_end: bool,
    /// 주 도구 모음에서 이 항목을 단추 대신 붙은 칸 묶음(세그먼트)으로 그린다: 칸 = 이 명령들(아이콘·툴팁·체크·누르기는
    /// 각 명령 것). 이 명령 자신은 사용자 지정 목록의 한 항목(켜고 끄기)과 넘침 메뉴 항목으로만 쓰인다([`Self::toolbar_segments`]).
    toolbar_segments: Vec<SharedString>,
    /// 메뉴 막대에 없어도 도구 모음 사용자 지정 후보로 둔다([`ActionRegistry::set_toolbar_candidate`]).
    toolbar_candidate: bool,
    /// 활동 바(창 왼쪽 세로 줄) 기본 자리(묶음 `quick`/`manage`, 순서).
    activity: Option<(SharedString, u32)>,
}

impl ActionSpec {
    /// `id`로 `action`을 등록한다. 문구 키는 `action.<id>`로 정해진다.
    pub fn new(id: impl Into<SharedString>, action: impl Action) -> Self {
        Self::boxed(id, Box::new(action))
    }

    /// 이미 상자에 담긴 액션으로 만든다.
    pub fn boxed(id: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        Self {
            id: id.into(),
            action,
            keys: Vec::new(),
            menu: None,
            extra_menus: Vec::new(),
            popups: Vec::new(),
            icon: None,
            toolbar: None,
            toolbar_end: false,
            toolbar_segments: Vec::new(),
            toolbar_candidate: false,
            activity: None,
            in_palette: true,
            checked: None,
            enabled: None,
            dynamic_label: None,
            menu_visible: None,
            popup_visible: None,
            popup_enabled: None,
            palette_title: None,
        }
    }

    /// 팝업 메뉴에 보이는가([`ActionRegistry::set_popup_visible_when`]). 조건이 없으면 `true`.
    pub fn is_popup_visible(&self, cx: &App) -> bool {
        self.popup_visible.as_ref().is_none_or(|f| f(cx))
    }

    /// 팝업 메뉴에서 켜져 있는가: `enabled_when` AND 팝업 전용 조건([`ActionRegistry::set_popup_enabled_when`]).
    pub fn is_popup_enabled(&self, cx: &App) -> bool {
        self.is_enabled(cx) && self.popup_enabled.as_ref().is_none_or(|f| f(cx))
    }

    /// 메뉴 막대에 보이는가([`ActionRegistry::set_menu_visible_when`]). 조건이 없으면 `true`.
    pub fn is_menu_visible(&self, cx: &App) -> bool {
        self.menu_visible.as_ref().is_none_or(|f| f(cx))
    }

    /// 기본 단축키를 더한다(여러 번 부르면 모두 등록된다).
    pub fn key(mut self, keystrokes: impl Into<String>) -> Self {
        self.keys.push(KeySpec {
            keystrokes: keystrokes.into(),
            context: None,
        });
        self
    }

    /// 키 문맥 안에서만 쓰는 단축키를 더한다.
    pub fn key_in(mut self, keystrokes: impl Into<String>, context: impl Into<String>) -> Self {
        self.keys.push(KeySpec {
            keystrokes: keystrokes.into(),
            context: Some(context.into()),
        });
        self
    }

    /// 메뉴에 놓는다. `order`의 백의 자리가 묶음이다([`MenuPlacement`]).
    pub fn menu(mut self, path: impl Into<String>, order: u32) -> Self {
        self.menu = Some(MenuPlacement {
            path: path.into(),
            order,
        });
        self
    }

    /// 팝업(문맥) 메뉴 묶음 `group`에 놓는다. 묶음 이름은 메뉴 경로와 같은 형식(`explorer/node`)이고
    /// 미리 등록하지 않는다. `order`의 백의 자리가 구분선 묶음이다. 여러 번 부르면 여러 묶음에 놓인다.
    pub fn popup(mut self, group: impl Into<String>, order: u32) -> Self {
        self.popups.push(MenuPlacement {
            path: group.into(),
            order,
        });
        self
    }

    /// 주 도구 모음에 단추로 놓는다. 묶음(`group`)이 바뀌면 구분선이 들어가고, 묶음은 그 안의 가장 작은
    /// `order` 순서로, 단추는 `order` 순서로 놓인다. 아이콘([`Self::icon`])이 있어야 그려진다.
    pub fn toolbar(mut self, group: impl Into<SharedString>, order: u32) -> Self {
        self.toolbar = Some((group.into(), order));
        self
    }

    pub fn toolbar_placement(&self) -> Option<&(SharedString, u32)> {
        self.toolbar.as_ref()
    }

    /// [`Self::toolbar`]와 같되 그 묶음을 주 도구 모음 **오른쪽 끝**에 붙인다(가운데는 늘어나는 빈 칸). 오른쪽 묶음은
    /// 넘침(`»`)에서 사라지지 않고 왼쪽 단추부터 넘친다. 같은 묶음의 다른 명령도 함께 오른쪽이다
    /// ([`ActionRegistry::set_toolbar_end`]로도 정한다).
    pub fn toolbar_end(mut self, group: impl Into<SharedString>, order: u32) -> Self {
        self.toolbar = Some((group.into(), order));
        self.toolbar_end = true;
        self
    }

    /// 주 도구 모음에서 이 항목을 `members` 명령들의 **세그먼트**(붙은 칸 묶음, 고른 칸만 채움)로 그린다
    /// (`lumi_shell::chrome::command_segments`). 보기 형태 편집기/나란히/미리보기 같은 "하나만 고르는" 명령 묶음에 쓴다.
    pub fn toolbar_segments(mut self, members: &[&str]) -> Self {
        self.toolbar_segments = members.iter().map(|m| SharedString::from(m.to_string())).collect();
        self
    }

    /// 메뉴 막대에 없어도 도구 모음 사용자 지정 후보인가([`ActionRegistry::set_toolbar_candidate`]).
    pub fn is_toolbar_candidate(&self) -> bool {
        self.toolbar_candidate
    }

    /// 세그먼트 칸 명령들(없으면 빈 목록 = 보통 단추).
    pub fn toolbar_segment_ids(&self) -> &[SharedString] {
        &self.toolbar_segments
    }

    /// 활동 바(창 왼쪽 세로 아이콘 줄)에 기본으로 놓는다. 묶음은 [`ACTIVITY_QUICK`](crate::activity_bar::QUICK)(빠른 동작)
    /// 또는 [`MANAGE`](crate::activity_bar::MANAGE)(맨 아래 관리). 아이콘이 있어야 그려진다.
    pub fn activity(mut self, group: impl Into<SharedString>, order: u32) -> Self {
        self.activity = Some((group.into(), order));
        self
    }

    pub fn activity_placement(&self) -> Option<&(SharedString, u32)> {
        self.activity.as_ref()
    }

    /// 메뉴 항목 아이콘.
    pub fn icon(mut self, icon: gpui_kit::assets::IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_name(&self) -> Option<&gpui_kit::assets::IconName> {
        self.icon.as_ref()
    }

    /// 실행 가능 조건. 메뉴·팝업 메뉴에서 `false`면 흐리게 보인다(처리기는 그래도 스스로 확인해야 한다).
    pub fn enabled_when(mut self, f: impl Fn(&App) -> bool + 'static) -> Self {
        self.enabled = Some(Rc::new(f));
        self
    }

    /// 명령 팔레트에서 숨긴다(기본은 보인다).
    pub fn hidden_in_palette(mut self) -> Self {
        self.in_palette = false;
        self
    }

    /// 메뉴 이름을 실행 중에 정한다(문구 카탈로그 대신). `None`을 돌려주면 그 항목을 메뉴에서 뺀다.
    /// 앱 메뉴 막대의 접근 키는 이름의 첫 글자가 숫자일 때 그 숫자다(`1 파일.sql`). 최근 파일 목록 같은 데 쓴다.
    /// 명령 팔레트는 문구 카탈로그 제목을 쓰므로 보통 [`Self::hidden_in_palette`]와 함께 쓴다.
    pub fn dynamic_label(mut self, f: impl Fn(&App) -> Option<String> + 'static) -> Self {
        self.dynamic_label = Some(Rc::new(f));
        self
    }

    /// 명령 팔레트 제목을 실행 중에 정한다(사용자가 이름을 붙이는 슬롯 명령 — 사용자 AI 함수 등). `None`을 돌려주면 팔레트에서
    /// 뺀다(빈 슬롯). 메뉴 이름은 [`Self::dynamic_label`]이 따로 정한다.
    pub fn palette_title(mut self, f: impl Fn(&App) -> Option<String> + 'static) -> Self {
        self.palette_title = Some(Rc::new(f));
        self
    }

    /// 팔레트 동적 제목: 없는 명령이면 `None`, 있으면 `Some(제목 또는 숨김)`.
    pub fn dynamic_palette_title(&self, cx: &App) -> Option<Option<String>> {
        self.palette_title.as_ref().map(|f| f(cx))
    }

    /// 동적 이름: 동적 이름이 없는 명령이면 `None`, 있으면 `Some(이름 또는 숨김)`.
    pub fn dynamic_title(&self, cx: &App) -> Option<Option<String>> {
        self.dynamic_label.as_ref().map(|f| f(cx))
    }

    /// 메뉴 체크 표시 상태를 정한다.
    pub fn checked(mut self, f: impl Fn(&App) -> bool + 'static) -> Self {
        self.checked = Some(Rc::new(f));
        self
    }

    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// 문구 키: `action.<id>`.
    pub fn title_key(&self) -> String {
        title_key(&self.id)
    }

    pub fn action(&self) -> &dyn Action {
        self.action.as_ref()
    }

    pub fn keys(&self) -> &[KeySpec] {
        &self.keys
    }

    pub fn menu_placement(&self) -> Option<&MenuPlacement> {
        self.menu.as_ref()
    }

    /// 주 자리 다음에 더 놓인 메뉴 자리들.
    pub fn extra_menu_placements(&self) -> &[MenuPlacement] {
        &self.extra_menus
    }

    /// 주 자리와 더 놓인 자리 모두.
    pub fn menu_placements(&self) -> impl Iterator<Item = &MenuPlacement> {
        self.menu.iter().chain(self.extra_menus.iter())
    }

    pub fn in_palette(&self) -> bool {
        self.in_palette
    }

    /// 체크 상태. 체크 함수가 없으면 `false`.
    pub fn is_checked(&self, cx: &App) -> bool {
        self.checked.as_ref().is_some_and(|f| f(cx))
    }

    pub fn checked_fn(&self) -> Option<&CheckedFn> {
        self.checked.as_ref()
    }

    /// 실행 가능 여부. 조건 함수가 없으면 `true`.
    /// 켜짐 판정 함수가 있는가(없으면 늘 켜져 있다).
    pub fn has_enabled_when(&self) -> bool {
        self.enabled.is_some()
    }

    pub fn is_enabled(&self, cx: &App) -> bool {
        self.enabled.as_ref().is_none_or(|f| f(cx))
    }

    pub fn popup_placements(&self) -> &[MenuPlacement] {
        &self.popups
    }
}

impl fmt::Debug for ActionSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionSpec")
            .field("id", &self.id)
            .field("action", &self.action.name())
            .field("keys", &self.keys)
            .field("menu", &self.menu)
            .field("popups", &self.popups)
            .field("in_palette", &self.in_palette)
            .finish_non_exhaustive()
    }
}

/// 액션 ID의 문구 키.
pub fn title_key(id: &str) -> String {
    format!("action.{id}")
}

/// 메뉴 경로의 문구 키: `view/appearance` → `menu.view.appearance`.
pub fn menu_title_key(path: &str) -> String {
    format!("menu.{}", path.replace('/', "."))
}

/// ID 형식: 점으로 구분한 마디 2개 이상, 마디는 소문자·숫자·`_`.
fn is_valid_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

fn is_valid_menu_path(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

/// 접근 키를 `&`로 표시한 메뉴 이름을 만든다(포크 메뉴가 `&` 다음 글자에 밑줄을 긋는다).
///
/// - 이름에 접근 키 글자가 있으면(ASCII, 대소문자 무시) 그 첫 글자 앞에 `&`: `Edit` + E → `&Edit`.
/// - 없으면(한국어 이름 등) 뒤에 `(&X)`, 끝의 줄임표는 그 뒤로: `편집` + E → `편집(&E)`, `저장...` + S → `저장(&S)...`.
/// - 이름의 `&` 글자는 `&&`로 바꾼다.
pub fn mnemonic_label(label: &str, key: Option<char>) -> String {
    let escaped = label.replace('&', "&&");
    let Some(key) = key else {
        return escaped;
    };
    match escaped
        .char_indices()
        .find(|(_, c)| c.eq_ignore_ascii_case(&key))
    {
        Some((i, _)) => format!("{}&{}", &escaped[..i], &escaped[i..]),
        // 한글 Windows 표준: 줄임표 앞에 접근 키를 둔다. `저장(&S)...`
        None => {
            let body = escaped.trim_end_matches(['.', '…']);
            format!("{body}(&{}){}", key.to_ascii_uppercase(), &escaped[body.len()..])
        }
    }
}

/// 문구 함수: 키를 받아 문구를 돌려준다. 실행 중에는 `lumi_i18n::global()`을 쓴다.
pub trait Translate {
    /// 키에 문구가 있는가(현재 언어 또는 폴백 언어).
    fn has(&self, key: &str) -> bool;
    fn tr(&self, key: &str) -> String;
}

impl Translate for lumi_i18n::I18n {
    fn has(&self, key: &str) -> bool {
        lumi_i18n::I18n::has(self, key)
    }
    fn tr(&self, key: &str) -> String {
        lumi_i18n::I18n::tr(self, key)
    }
}

/// 명령 목록. GPUI 전역(`Global`)으로 두고 [`ActionRegistry::global`]로 읽는다.
#[derive(Default)]
pub struct ActionRegistry {
    /// 등록 순서대로.
    specs: Vec<ActionSpec>,
    by_id: BTreeMap<SharedString, usize>,
    /// 메뉴 경로 → 순서. 최상위 메뉴는 이 순서로 놓이고, 하위 메뉴는 부모 안에서 이 순서로 놓인다.
    menus: BTreeMap<String, u32>,
    /// 팝업 하위 메뉴 경로(`explorer/relation/sql`) → 부모 팝업 묶음 안의 순서.
    popup_menus: BTreeMap<String, u32>,
    /// [`Self::move_menu`]로 옮긴 메뉴 경로 → 이름 문구를 읽을 옛 경로.
    menu_titles: BTreeMap<String, String>,
    /// 주 도구 모음 오른쪽 끝에 붙는 묶음([`ActionSpec::toolbar_end`]·[`Self::set_toolbar_end`]).
    toolbar_end: std::collections::BTreeSet<SharedString>,
}

impl Global for ActionRegistry {}

impl ActionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 전역 레지스트리.
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// 메뉴를 등록한다. 하위 메뉴(`view/appearance`)는 부모가 먼저 있어야 한다.
    pub fn add_menu(&mut self, path: impl Into<String>, order: u32) -> Result<(), RegistryError> {
        let path = path.into();
        if !is_valid_menu_path(&path) {
            return Err(RegistryError::UnknownMenu {
                id: String::new(),
                menu: path,
            });
        }
        if self.menus.contains_key(&path) {
            return Err(RegistryError::DuplicateMenu(path));
        }
        if let Some((parent, _)) = path.rsplit_once('/')
            && !self.menus.contains_key(parent)
        {
            return Err(RegistryError::UnknownMenu {
                id: String::new(),
                menu: parent.to_string(),
            });
        }
        self.menus.insert(path, order);
        Ok(())
    }

    /// 팝업(문맥) 메뉴 안의 하위 메뉴를 등록한다. `path`는 부모 묶음 + `/` + 이름(`explorer/relation/sql`)이고,
    /// 부모 묶음 안에서 `order` 자리(백의 자리가 구분선 묶음)에 놓인다. 항목은 `ActionSpec::popup(path, …)`로 넣는다.
    /// 제목은 `menu.<경로를 점으로>` 문구, 접근 키는 그 `.key`. 항목이 없으면 그리지 않는다.
    pub fn add_popup_menu(&mut self, path: impl Into<String>, order: u32) -> Result<(), RegistryError> {
        let path = path.into();
        if !is_valid_menu_path(&path) || !path.contains('/') {
            return Err(RegistryError::UnknownMenu { id: String::new(), menu: path });
        }
        if self.popup_menus.contains_key(&path) {
            return Err(RegistryError::DuplicateMenu(path));
        }
        self.popup_menus.insert(path, order);
        Ok(())
    }

    /// 명령을 등록한다. ID 형식, 중복, 단축키, 키 문맥, 메뉴 경로를 검사한다.
    pub fn register(&mut self, spec: ActionSpec) -> Result<(), RegistryError> {
        let id = spec.id.to_string();
        if !is_valid_id(&id) {
            return Err(RegistryError::InvalidId(id));
        }
        if self.by_id.contains_key(&spec.id) {
            return Err(RegistryError::DuplicateId(id));
        }
        for k in &spec.keys {
            let parses = !k.keystrokes.trim().is_empty()
                && k.keystrokes
                    .split_whitespace()
                    .all(|s| Keystroke::parse(s).is_ok());
            if !parses {
                return Err(RegistryError::InvalidKey {
                    id,
                    key: k.keystrokes.clone(),
                });
            }
            if let Some(c) = &k.context
                && KeyBindingContextPredicate::parse(c).is_err()
            {
                return Err(RegistryError::InvalidContext {
                    id,
                    context: c.clone(),
                });
            }
        }
        if let Some(p) = spec.popups.iter().find(|p| !is_valid_menu_path(&p.path)) {
            return Err(RegistryError::UnknownMenu {
                id,
                menu: p.path.clone(),
            });
        }
        if let Some(m) = &spec.menu
            && !self.menus.contains_key(&m.path)
        {
            return Err(RegistryError::UnknownMenu {
                id,
                menu: m.path.clone(),
            });
        }
        if spec.toolbar_end
            && let Some((g, _)) = &spec.toolbar
        {
            self.toolbar_end.insert(g.clone());
        }
        self.by_id.insert(spec.id.clone(), self.specs.len());
        self.specs.push(spec);
        Ok(())
    }

    /// 주 도구 모음 묶음 `group`을 오른쪽 끝에 붙일지 정한다(앱 위젯 묶음에도 쓴다).
    pub fn set_toolbar_end(&mut self, group: &str, end: bool) {
        if end {
            self.toolbar_end.insert(SharedString::from(group.to_string()));
        } else {
            self.toolbar_end.remove(group);
        }
    }

    /// 오른쪽 끝 묶음들.
    pub fn toolbar_end_groups(&self) -> &std::collections::BTreeSet<SharedString> {
        &self.toolbar_end
    }

    /// 메뉴 막대에 없는 명령(단축키·문맥 메뉴로만 닿는 것)을 도구 모음 사용자 지정 후보로 둔다: 기본 도구 모음에서 뺀 명령을
    /// 사용자가 "더 추가 ▸"(맨 끝 묶음)·사용자 지정 대화상자에서 다시 올릴 수 있게.
    pub fn set_toolbar_candidate(&mut self, id: &str) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].toolbar_candidate = true;
        Ok(())
    }

    /// 이미 등록된 명령을 세그먼트 항목으로 바꾼다([`ActionSpec::toolbar_segments`]). 빈 목록이면 보통 단추로 되돌린다.
    pub fn set_toolbar_segments(&mut self, id: &str, members: &[&str]) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].toolbar_segments = members.iter().map(|m| SharedString::from(m.to_string())).collect();
        Ok(())
    }

    /// 이미 등록된 명령의 메뉴 자리를 옮긴다(셸 표준 명령을 앱 메뉴로 옮길 때. 예: 설정 → 도구).
    /// 명령 ID·단축키는 그대로다.
    pub fn move_to_menu(&mut self, id: &str, path: impl Into<String>, order: u32) -> Result<(), RegistryError> {
        let path = path.into();
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        if !self.menus.contains_key(&path) {
            return Err(RegistryError::UnknownMenu { id: id.to_string(), menu: path });
        }
        self.specs[ix].menu = Some(MenuPlacement { path, order });
        Ok(())
    }

    /// 이미 등록된 명령을 다른 메뉴에도 놓는다(같은 액션·단축키, 중복 등록 없음. 예: 보기 > 도구 창 > 히스토리를
    /// 도구 메뉴에도).
    pub fn also_in_menu(&mut self, id: &str, path: impl Into<String>, order: u32) -> Result<(), RegistryError> {
        let path = path.into();
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        if !self.menus.contains_key(&path) {
            return Err(RegistryError::UnknownMenu { id: id.to_string(), menu: path });
        }
        self.specs[ix].extra_menus.push(MenuPlacement { path, order });
        Ok(())
    }

    /// ID로 찾는다.
    pub fn get(&self, id: &str) -> Option<&ActionSpec> {
        self.by_id.get(id).map(|&i| &self.specs[i])
    }

    /// 액션 값으로 ID를 찾는다(메뉴·단축키로 들어온 액션의 ID를 기록할 때).
    pub fn id_of(&self, action: &dyn Action) -> Option<&SharedString> {
        self.specs
            .iter()
            .find(|s| s.action.partial_eq(action))
            .map(|s| &s.id)
    }

    /// 등록 순서대로 모든 ID.
    pub fn ids(&self) -> impl Iterator<Item = &SharedString> {
        self.specs.iter().map(|s| &s.id)
    }

    /// 등록 순서대로 모든 명령.
    pub fn specs(&self) -> &[ActionSpec] {
        &self.specs
    }

    /// 명령이 놓인 팝업 묶음 경로 전부(하위 메뉴 경로 포함, 정렬). 접근 키 검사 같은 시험용.
    pub fn popup_groups(&self) -> std::collections::BTreeSet<String> {
        self.specs.iter().flat_map(|s| s.popups.iter().map(|p| p.path.clone())).collect()
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// 실행할 액션(원형의 복제본).
    pub fn build_action(&self, id: &str) -> Result<Box<dyn Action>, RegistryError> {
        self.get(id)
            .map(|s| s.action.boxed_clone())
            .ok_or_else(|| RegistryError::UnknownId(id.to_string()))
    }

    /// 화면 제목. 현재 언어 → 폴백 언어(영어) → ID 순서로 고른다.
    pub fn title(&self, id: &str, tr: &dyn Translate) -> String {
        let key = title_key(id);
        if tr.has(&key) {
            tr.tr(&key)
        } else {
            id.to_string()
        }
    }

    /// 접근 키: 문구 `<키>.key`(Fluent `<키>-key = X`)의 첫 글자. 없으면 `None`.
    pub fn access_key(key: &str, tr: &dyn Translate) -> Option<char> {
        let k = format!("{key}.key");
        tr.has(&k)
            .then(|| tr.tr(&k).trim().chars().next())
            .flatten()
            .filter(|c| c.is_ascii_alphanumeric())
    }

    /// 메뉴(막대·문맥)에 쓸 항목 이름. 문구 `action.<id>.menu`(Fluent `action-<id>-menu`)가 있으면 그것 — 팔레트용
    /// 제목의 접두어('ERD ', '디자이너: ')를 뺀 짧은 이름(docs/47 D8) — , 없으면 [`Self::title`].
    pub fn menu_item_title(&self, id: &str, tr: &dyn Translate) -> String {
        let key = format!("{}.menu", title_key(id));
        if tr.has(&key) { tr.tr(&key) } else { self.title(id, tr) }
    }

    /// 메뉴에 쓸 항목 이름(접근 키를 `&`로 표시). [`mnemonic_label`] 규칙, 이름은 [`Self::menu_item_title`].
    pub fn menu_label(&self, id: &str, tr: &dyn Translate) -> String {
        mnemonic_label(&self.menu_item_title(id, tr), Self::access_key(&title_key(id), tr))
    }

    /// 메뉴에 쓸 메뉴 이름(접근 키를 `&`로 표시).
    pub fn menu_bar_label(&self, path: &str, tr: &dyn Translate) -> String {
        mnemonic_label(&self.menu_title(path, tr), Self::access_key(&self.menu_key_of(path), tr))
    }

    /// 메뉴 경로의 문구 키. [`Self::move_menu`]로 옮긴 경로는 옛 경로의 문구를 그대로 쓴다.
    fn menu_key_of(&self, path: &str) -> String {
        menu_title_key(self.menu_titles.get(path).map_or(path, String::as_str))
    }

    // ───── 메뉴 재배치(docs/47: 등록이 모두 끝난 뒤 한 곳에서 자리를 정한다. ID·단축키는 그대로) ─────

    /// 명령의 메뉴 자리를 하나로 정한다(주 자리를 바꾸고 더 놓인 자리는 지운다).
    pub fn place(&mut self, id: &str, path: &str, order: u32) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        if !self.menus.contains_key(path) {
            return Err(RegistryError::UnknownMenu { id: id.to_string(), menu: path.to_string() });
        }
        self.specs[ix].menu = Some(MenuPlacement { path: path.to_string(), order });
        self.specs[ix].extra_menus.clear();
        Ok(())
    }

    /// 이미 등록된 명령의 주 도구 모음 자리(묶음, 순서)를 정한다(`None` = 도구 모음에서 뺀다). 앱이 등록을 모두 마친 뒤 한 곳에서
    /// 도구 모음 밴드를 짤 때 쓴다(델파이 MDStudio `MD_BANDS`). 명령 ID·단축키·메뉴는 그대로다.
    pub fn set_toolbar(&mut self, id: &str, place: Option<(&str, u32)>) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].toolbar = place.map(|(g, o)| (SharedString::from(g.to_string()), o));
        Ok(())
    }

    /// 이미 등록된 명령의 활동 바 기본 자리(`ActionSpec::activity`)를 정하거나(`Some((묶음, 순서))`) 뺀다(`None`).
    /// 셸 공용 명령이나 다른 모듈이 등록한 명령을 한 앱의 활동 바 빠른 동작에만 올릴 때 쓴다(MDStudio 새 문서·열기·저장).
    pub fn set_activity(&mut self, id: &str, place: Option<(&str, u32)>) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].activity = place.map(|(g, o)| (SharedString::from(g.to_string()), o));
        Ok(())
    }

    /// 이미 등록된 명령의 아이콘을 정한다(도구 모음 단추·메뉴 왼쪽 아이콘).
    pub fn set_icon(&mut self, id: &str, icon: gpui_kit::assets::IconName) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].icon = Some(icon);
        Ok(())
    }

    /// 이미 등록된 명령의 **기본** 단축키(문맥 없는 것)를 바꾼다. 문맥 키(`key_in`)는 그대로 둔다. 셸 공용 명령의 키를 한 앱에서만
    /// 바꿀 때 쓴다(예: 델파이 MDStudio 는 설정을 원본 키 Ctrl+, 로). 사용자 재정의(`keymap.toml`)는
    /// 이 기본 위에 그대로 얹힌다. 키 글이 틀리면 아무것도 바꾸지 않고 오류.
    pub fn set_keys(&mut self, id: &str, keys: &[&str]) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        for k in keys {
            let parses = !k.trim().is_empty() && k.split_whitespace().all(|s| Keystroke::parse(s).is_ok());
            if !parses {
                return Err(RegistryError::InvalidKey { id: id.to_string(), key: k.to_string() });
            }
        }
        let spec = &mut self.specs[ix];
        spec.keys.retain(|k| k.context.is_some());
        let at = 0;
        for (n, k) in keys.iter().enumerate() {
            spec.keys.insert(at + n, KeySpec { keystrokes: k.to_string(), context: None });
        }
        Ok(())
    }

    /// 명령을 메뉴 막대에서 뺀다(단축키·팔레트·문맥 메뉴는 그대로).
    pub fn unplace(&mut self, id: &str) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].menu = None;
        self.specs[ix].extra_menus.clear();
        Ok(())
    }

    /// 메뉴(와 그 하위 메뉴)를 지운다. 거기 놓였던 명령은 메뉴 막대에서 빠진다.
    pub fn remove_menu(&mut self, path: &str) -> Result<(), RegistryError> {
        if self.menus.remove(path).is_none() {
            return Err(RegistryError::UnknownMenu { id: String::new(), menu: path.to_string() });
        }
        let prefix = format!("{path}/");
        self.menus.retain(|p, _| !p.starts_with(&prefix));
        let gone = |p: &str| p == path || p.starts_with(&prefix);
        for s in &mut self.specs {
            if s.menu.as_ref().is_some_and(|m| gone(&m.path)) {
                s.menu = None;
            }
            s.extra_menus.retain(|m| !gone(&m.path));
        }
        Ok(())
    }

    /// 메뉴를 다른 자리로 옮긴다(`edit/case` → `code/case`). 하위 메뉴와 놓인 명령이 함께 가고, 이름·접근 키는
    /// 옛 경로의 문구(`menu.edit.case`)를 그대로 쓴다. 새 부모가 먼저 있어야 한다.
    pub fn move_menu(&mut self, old: &str, new: &str, order: u32) -> Result<(), RegistryError> {
        if !self.menus.contains_key(old) {
            return Err(RegistryError::UnknownMenu { id: String::new(), menu: old.to_string() });
        }
        if !is_valid_menu_path(new) || self.menus.contains_key(new) {
            return Err(RegistryError::DuplicateMenu(new.to_string()));
        }
        if let Some((parent, _)) = new.rsplit_once('/')
            && !self.menus.contains_key(parent)
        {
            return Err(RegistryError::UnknownMenu { id: String::new(), menu: parent.to_string() });
        }
        let prefix = format!("{old}/");
        let rename = |p: &str| -> Option<String> {
            if p == old {
                Some(new.to_string())
            } else {
                p.strip_prefix(&prefix).map(|rest| format!("{new}/{rest}"))
            }
        };
        let moved: Vec<(String, u32)> = self.menus.iter().filter(|(p, _)| rename(p).is_some()).map(|(p, o)| (p.clone(), *o)).collect();
        for (p, o) in moved {
            self.menus.remove(&p);
            let to = rename(&p).expect("위에서 고름");
            let title_from = self.menu_titles.remove(&p).unwrap_or(p);
            self.menus.insert(to.clone(), if to == new { order } else { o });
            self.menu_titles.insert(to, title_from);
        }
        for s in &mut self.specs {
            for m in s.menu.iter_mut().chain(s.extra_menus.iter_mut()) {
                if let Some(to) = rename(&m.path) {
                    m.path = to;
                }
            }
        }
        Ok(())
    }

    /// 메뉴의 자리(최상위면 메뉴 막대 차례, 하위 메뉴면 부모 안의 order)를 바꾼다.
    pub fn set_menu_order(&mut self, path: &str, order: u32) -> Result<(), RegistryError> {
        match self.menus.get_mut(path) {
            Some(o) => {
                *o = order;
                Ok(())
            }
            None => Err(RegistryError::UnknownMenu { id: String::new(), menu: path.to_string() }),
        }
    }

    /// 메뉴 막대에 보일 조건을 단다(`false`면 그 항목을 메뉴 막대에서 감춘다 — docs/47 D3: 지금 탭 종류에
    /// 맞지 않는 SQL·JS 명령). 팔레트·단축키·문맥 메뉴는 그대로.
    pub fn set_menu_visible_when(&mut self, id: &str, f: impl Fn(&App) -> bool + 'static) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].menu_visible = Some(Rc::new(f));
        Ok(())
    }

    /// 이미 등록한 명령의 켜짐 조건에 조건을 **더 건다**(둘 다 참이어야 켜진다; 조건이 없던 명령은 이 조건만).
    /// 앱이 「지금 탭 종류에 맞는 명령만」처럼 여러 명령에 한꺼번에 거는 조건에 쓴다.
    pub fn and_enabled_when(&mut self, id: &str, f: impl Fn(&App) -> bool + 'static) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        let old = self.specs[ix].enabled.take();
        self.specs[ix].enabled = Some(Rc::new(move |cx| old.as_ref().is_none_or(|g| g(cx)) && f(cx)));
        Ok(())
    }

    /// 팝업(문맥) 메뉴에서 이 조건이 거짓이면 항목을 **감춘다**(흐리게 두지 않는다). 메뉴 막대·팔레트·단축키는 그대로.
    pub fn set_popup_visible_when(&mut self, id: &str, f: impl Fn(&App) -> bool + 'static) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].popup_visible = Some(Rc::new(f));
        Ok(())
    }

    /// 팝업(문맥) 메뉴에서만 더 거는 켜짐 조건(예: 클립보드에 내용이 있을 때만 붙여넣기). 메뉴 막대는 `enabled_when` 그대로.
    /// 팝업(문맥) 메뉴에서 이 명령이 꺼져 있으면 흐리게 두지 않고 **숨긴다** — 그 자리에 해당 없는 항목(이미 접힌 절의 「접기」,
    /// 맨 위 수준 제목의 「올리기」 …)이 메뉴를 길게 만들지 않게. 켜짐 조건(`enabled_when`·팝업 전용 조건)을 보임 조건으로도 쓴다.
    /// 이미 건 보임 조건이 있으면 둘 다 만족해야 보인다. 메뉴 막대·도구 모음의 흐림은 그대로다.
    pub fn hide_when_disabled_in_popups(&mut self, id: &str) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        let spec = &mut self.specs[ix];
        let (enabled, popup_enabled, visible) = (spec.enabled.clone(), spec.popup_enabled.clone(), spec.popup_visible.take());
        spec.popup_visible = Some(Rc::new(move |cx: &App| {
            enabled.as_ref().is_none_or(|f| f(cx)) && popup_enabled.as_ref().is_none_or(|f| f(cx)) && visible.as_ref().is_none_or(|f| f(cx))
        }));
        Ok(())
    }

    pub fn set_popup_enabled_when(&mut self, id: &str, f: impl Fn(&App) -> bool + 'static) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].popup_enabled = Some(Rc::new(f));
        Ok(())
    }

    /// 이 명령을 명령 팔레트에서 숨긴다(등록한 뒤에 앱이 기능을 잠시 막을 때). 메뉴·키는 그대로.
    pub fn hide_in_palette(&mut self, id: &str) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].in_palette = false;
        Ok(())
    }

    /// 팝업(문맥) 메뉴 묶음 `group` 안의 자리를 정한다(없으면 더한다).
    pub fn place_popup(&mut self, id: &str, group: &str, order: u32) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        let popups = &mut self.specs[ix].popups;
        match popups.iter_mut().find(|p| p.path == group) {
            Some(p) => p.order = order,
            None => popups.push(MenuPlacement { path: group.to_string(), order }),
        }
        Ok(())
    }

    /// 팝업(문맥) 메뉴 묶음 `group`에서 뺀다.
    pub fn unplace_popup(&mut self, id: &str, group: &str) -> Result<(), RegistryError> {
        let &ix = self.by_id.get(id).ok_or_else(|| RegistryError::UnknownId(id.to_string()))?;
        self.specs[ix].popups.retain(|p| p.path != group);
        Ok(())
    }

    /// 메뉴 경로 전부(정렬). 시험용.
    pub fn menu_paths(&self) -> Vec<String> {
        self.menus.keys().cloned().collect()
    }

    /// 메뉴 경로의 순서(`add_menu`로 등록한 값, 하위 메뉴는 부모 안의 자리). 없는 경로면 `None`.
    pub fn menu_path_order(&self, path: &str) -> Option<u32> {
        self.menus.get(path).copied()
    }

    /// 최상위 메뉴 경로(메뉴 막대 순서).
    pub fn top_menus(&self) -> Vec<String> {
        let mut v: Vec<(&u32, &String)> = self.menus.iter().filter(|(p, _)| !p.contains('/')).map(|(p, o)| (o, p)).collect();
        v.sort();
        v.into_iter().map(|(_, p)| p.clone()).collect()
    }

    /// 최상위 메뉴의 접근 키들(Alt+글자 바인딩).
    pub fn top_menu_access_keys(&self, tr: &dyn Translate) -> Vec<char> {
        self.menus
            .keys()
            .filter(|p| !p.contains('/'))
            .filter_map(|p| Self::access_key(&self.menu_key_of(p), tr))
            .map(|c| c.to_ascii_lowercase())
            .collect()
    }

    /// 주 도구 모음 항목: (묶음, 순서, ID) 목록을 묶음 순서·항목 순서로. 아이콘 없는 것은 뺀다.
    pub fn toolbar_items(&self) -> Vec<(SharedString, u32, SharedString)> {
        let mut items: Vec<(SharedString, u32, SharedString)> = self
            .specs
            .iter()
            .filter(|s| s.icon.is_some())
            .filter_map(|s| s.toolbar.as_ref().map(|(g, o)| (g.clone(), *o, s.id.clone())))
            .collect();
        let group_min = |g: &SharedString, items: &[(SharedString, u32, SharedString)]| {
            items.iter().filter(|(x, ..)| x == g).map(|(_, o, _)| *o).min().unwrap_or(0)
        };
        let snapshot = items.clone();
        items.sort_by_key(|(g, o, _)| (group_min(g, &snapshot), g.clone(), *o));
        items
    }

    /// 액션의 **메뉴** 아이콘. 체크 표시를 쓰는 명령(토글·라디오)은 아이콘 없이 만든다 — 체크와 아이콘이 한 줄에 겹치면 어느 쪽이
    /// 상태인지 흐려진다(사용자 결정 2026-11-04). 도구 모음·활동 바 단추는 [`ActionSpec::icon_name`]을 따로 읽어 영향이 없다.
    pub fn icon_for(&self, action: &dyn Action) -> Option<gpui_kit::assets::IconName> {
        self.specs
            .iter()
            .find(|s| s.action.partial_eq(action))
            .filter(|s| s.checked.is_none())
            .and_then(|s| s.icon)
    }

    /// 메뉴 제목. 문구가 없으면 경로의 마지막 마디.
    pub fn menu_title(&self, path: &str, tr: &dyn Translate) -> String {
        let key = self.menu_key_of(path);
        if tr.has(&key) {
            tr.tr(&key)
        } else {
            path.rsplit('/').next().unwrap_or(path).to_string()
        }
    }

    /// 모든 기본 단축키를 GPUI 키 바인딩으로 만든다. `cx.bind_keys(...)`에 넘긴다.
    pub fn key_bindings(&self) -> Vec<KeyBinding> {
        let mut out = Vec::new();
        for spec in &self.specs {
            for k in &spec.keys {
                let context = k
                    .context
                    .as_deref()
                    .and_then(|c| KeyBindingContextPredicate::parse(c).ok())
                    .map(Rc::new);
                // register 에서 검사했으므로 실패하지 않는다. 그래도 실패하면 그 바인딩만 뺀다.
                match KeyBinding::load(
                    &k.keystrokes,
                    spec.action.boxed_clone(),
                    context,
                    false,
                    None,
                    &DummyKeyboardMapper,
                ) {
                    Ok(b) => out.push(b),
                    Err(e) => log::warn!("단축키 건너뜀 [{}] {}: {e}", spec.id, k.keystrokes),
                }
            }
        }
        out
    }

    /// 메뉴 막대를 만든다. 체크 상태는 `checked(spec)`로 묻는다(실행 중에는 `spec.is_checked(cx)`).
    ///
    /// - 최상위 메뉴는 `add_menu` 순서, 항목과 하위 메뉴는 `order` 순서(같으면 등록 순서).
    /// - `order`의 백의 자리가 바뀌면 구분선을 넣는다.
    /// - 항목이 하나도 없는 메뉴는 뺀다.
    pub fn build_menus(
        &self,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
    ) -> Vec<Menu> {
        self.build_menus_with(tr, checked, &|_| true)
    }

    /// [`Self::build_menus`]와 같고, `enabled(spec)`가 `false`인 항목은 흐리게 만든다.
    pub fn build_menus_with(
        &self,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
    ) -> Vec<Menu> {
        self.build_menus_inner(tr, checked, enabled, &|_| None, false)
    }

    /// 앱 메뉴 막대(Windows·Linux)용: 이름에 접근 키 `&` 표시가 들어간다. macOS 시스템 메뉴에는 쓰지 않는다.
    pub fn build_menus_with_mnemonics(
        &self,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
    ) -> Vec<Menu> {
        self.build_menus_inner(tr, checked, enabled, &|_| None, true)
    }

    /// [`Self::build_menus_with`]·[`Self::build_menus_with_mnemonics`]에 동적 이름(`label(spec)`, 보통
    /// [`ActionSpec::dynamic_title`])을 더한 것. `Some(None)`인 항목은 뺀다.
    pub fn build_menus_dynamic(
        &self,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
        label: &dyn Fn(&ActionSpec) -> Option<Option<String>>,
        mnemonics: bool,
    ) -> Vec<Menu> {
        self.build_menus_inner(tr, checked, enabled, label, mnemonics)
    }

    fn build_menus_inner(
        &self,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
        label: &dyn Fn(&ActionSpec) -> Option<Option<String>>,
        mnemonics: bool,
    ) -> Vec<Menu> {
        let mut tops: Vec<(&String, &u32)> = self
            .menus
            .iter()
            .filter(|(p, _)| !p.contains('/'))
            .collect();
        tops.sort_by_key(|(p, o)| (**o, p.as_str()));
        tops.into_iter()
            .filter_map(|(path, _)| self.build_menu(path, tr, checked, enabled, label, mnemonics))
            .collect()
    }

    fn build_menu(
        &self,
        path: &str,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
        label: &dyn Fn(&ActionSpec) -> Option<Option<String>>,
        mnemonics: bool,
    ) -> Option<Menu> {
        // (order, 등록 순서, 항목)
        enum Entry<'a> {
            Action(&'a ActionSpec, Option<String>),
            Submenu(Menu),
        }
        let mut entries: Vec<(u32, usize, Entry)> = Vec::new();
        for (ix, spec) in self.specs.iter().enumerate() {
            for m in spec.menu_placements().filter(|m| m.path == path) {
                let dynamic = match label(spec) {
                    Some(None) => continue,
                    Some(Some(name)) => Some(name),
                    None => None,
                };
                entries.push((m.order, ix, Entry::Action(spec, dynamic)));
            }
        }
        let prefix = format!("{path}/");
        for (sub, order) in &self.menus {
            let direct_child = sub
                .strip_prefix(&prefix)
                .is_some_and(|rest| !rest.contains('/'));
            if direct_child && let Some(menu) = self.build_menu(sub, tr, checked, enabled, label, mnemonics) {
                entries.push((*order, usize::MAX, Entry::Submenu(menu)));
            }
        }
        if entries.is_empty() {
            return None;
        }
        entries.sort_by_key(|(order, ix, _)| (*order, *ix));

        let mut items = Vec::new();
        let mut last_group = None;
        for (order, _, entry) in entries {
            let group = order / 100;
            if last_group.is_some_and(|g| g != group) {
                items.push(MenuItem::Separator);
            }
            last_group = Some(group);
            items.push(match entry {
                Entry::Action(spec, dynamic) => MenuItem::Action {
                    name: match (dynamic, mnemonics) {
                        (Some(name), true) => {
                            // 숫자로 시작하면(최근 파일·창 목록 `1 이름`) 그 숫자, 아니면 문구 카탈로그의 접근 키.
                            let key = name
                                .chars()
                                .next()
                                .filter(char::is_ascii_digit)
                                .or_else(|| Self::access_key(&spec.title_key(), tr));
                            mnemonic_label(&name, key).into()
                        }
                        (Some(name), false) => name.into(),
                        (None, true) => self.menu_label(&spec.id, tr).into(),
                        (None, false) => self.menu_item_title(&spec.id, tr).into(),
                    },
                    action: spec.action.boxed_clone(),
                    os_action: None,
                    checked: checked(spec),
                    disabled: !enabled(spec),
                },
                Entry::Submenu(menu) => MenuItem::Submenu(menu),
            });
        }
        Some(Menu {
            name: if mnemonics {
                self.menu_bar_label(path, tr).into()
            } else {
                self.menu_title(path, tr).into()
            },
            items,
            disabled: false,
        })
    }

    /// 팝업 메뉴 묶음 `group`의 항목. `order` 순서(같으면 등록 순서), 백의 자리가 바뀌면 구분선.
    /// 묶음에 항목이 없으면 빈 목록이다.
    pub fn popup_entries(
        &self,
        group: &str,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
    ) -> Vec<PopupEntry> {
        self.popup_entries_with(group, tr, checked, enabled, &|_| true)
    }

    /// [`Self::popup_entries`]에 보임 조건(`visible`이 거짓인 명령은 뺀다)을 더한 것.
    pub fn popup_entries_with(
        &self,
        group: &str,
        tr: &dyn Translate,
        checked: &dyn Fn(&ActionSpec) -> bool,
        enabled: &dyn Fn(&ActionSpec) -> bool,
        visible: &dyn Fn(&ActionSpec) -> bool,
    ) -> Vec<PopupEntry> {
        // (order, 등록 순서, 항목). 하위 메뉴는 같은 order 의 명령 뒤에 놓인다.
        let mut found: Vec<(u32, usize, PopupEntry)> = self
            .specs
            .iter()
            .enumerate()
            .flat_map(|(ix, spec)| {
                spec.popups
                    .iter()
                    .filter(|p| p.path == group)
                    .map(move |p| (p.order, ix, spec))
            })
            .filter(|(_, _, spec)| visible(spec))
            .map(|(order, ix, spec)| {
                (
                    order,
                    ix,
                    PopupEntry::Action {
                        id: spec.id.clone(),
                        title: self.menu_label(&spec.id, tr),
                        action: spec.action.boxed_clone(),
                        checked: checked(spec),
                        disabled: !enabled(spec),
                    },
                )
            })
            .collect();
        let prefix = format!("{group}/");
        for (sub, order) in &self.popup_menus {
            let direct_child = sub.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('/'));
            if !direct_child {
                continue;
            }
            let entries = self.popup_entries_with(sub, tr, checked, enabled, visible);
            if entries.is_empty() {
                continue;
            }
            found.push((
                *order,
                usize::MAX,
                PopupEntry::Submenu { path: sub.clone(), title: self.menu_bar_label(sub, tr), entries },
            ));
        }
        found.sort_by_key(|(order, ix, _)| (*order, *ix));
        let mut out = Vec::new();
        let mut last_group = None;
        for (order, _, entry) in found {
            let g = order / 100;
            if last_group.is_some_and(|l| l != g) {
                out.push(PopupEntry::Separator);
            }
            last_group = Some(g);
            out.push(entry);
        }
        out
    }
}

#[cfg(test)]
mod tests;
