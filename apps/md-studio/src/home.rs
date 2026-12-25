//! 홈 탭(2026-11-14 사용자 「sqlstudio처럼 홈 탭을 만들자」). SQLStudio 「시작」 탭(`apps/sql-studio/src/start`)의 구조를 따르되
//! MDStudio 의 명령·설정·최근 목록을 쓴다.
//!
//! - 문서 탭 줄의 한 탭이지만 문서가 아니다: 편집·저장 상태가 없고, 닫을 수 있고, 하나만 열린다(이미 있으면 그 탭으로).
//!   탭 영역(`area.rs`)이 첫 편집 그룹 맨 앞에 붙여 그린다 — 평평한 문서 목록(`DocArea::tabs`)에는 들지 않는다.
//! - 열리는 때: 시작할 때(`[home] open_at_start`, 기본 켬 — 실행 인자로 파일을 받았으면 열지 않는다), 모든 탭을 닫았을 때(늘),
//!   보기 > 홈(`view.home`, Alt+Home).
//! - 위에서 아래로: 머리(앱 이름·부제) → 시작 카드 → 최근 파일 | 최근 폴더(넓으면 나란히, 좁으면 한 열) → 배우기 → 팁.
//! - 키보드: Tab·Shift+Tab 또는 방향키로 옮기고 Enter·Space 로 누른다. 문맥 메뉴 키(Shift+F10)는 공용 문맥 메뉴가 받는다.
//! - 최근 파일은 파일 > 최근 파일과 같은 목록(`[files] recent`), 고정은 `[home] pinned`(순수 규칙은 [`model`]).

pub(crate) mod model;

use std::path::PathBuf;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _, h_flex,
    menu::{ContextMenuExt as _, PopupMenuItem},
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::chrome;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout::{self, IconSize};

use crate::area::AreaHandle;
use crate::prefs::Prefs;
use model::{FileRow, HomePrefs};

gpui_kit::actions!(md_home, [
    /// 홈 탭을 연다(이미 있으면 그 탭으로).
    ShowHome
]);

/// 시작 카드: (명령 ID, 아이콘).
const CARDS: [(&str, Lucide); 5] = [
    ("file.new", Lucide::FilePlus),
    ("file.new_from_template", Lucide::LayoutTemplate),
    ("file.open", Lucide::FolderOpen),
    ("file.open_folder", Lucide::FolderPlus),
    ("file.open_url", Lucide::Globe),
];

/// 배우기 줄 한 칸.
#[derive(Clone, Copy)]
enum Learn {
    /// 명령(제목·단축키는 레지스트리에서).
    Command(&'static str, Lucide),
    /// 설정 > MCP 쪽(명령이 따로 없다).
    McpSettings,
    /// 설명서의 「따라하기」 안내 쪽(docs/100 — 편마다 카드를 늘리지 않고 한 칸만).
    Tutorials,
}

const LEARN: [Learn; 5] = [
    Learn::Command("help.manual", Lucide::BookOpen),
    Learn::Tutorials,
    Learn::Command("tools.keymap", Lucide::Keyboard),
    Learn::Command("tools.scripts", Lucide::Puzzle),
    Learn::McpSettings,
];

/// 팁마다 단축키를 읽을 명령(`home-tip-N` 의 `{ $key }`). 차례가 곧 팁 번호.
const TIPS: [&str; model::TIP_COUNT] = [
    "app.command_palette",
    "view.preview",
    "edit.find_in_files",
    "go.find_file",
    "table.edit",
    "edit.paste_as_code",
    "tools.hangul_fix",
    "view.toggle_outline",
    "go.bookmark_toggle",
    "file.export",
];

/// 시험용 요소 ID.
pub(crate) fn card_id(action: &str) -> SharedString {
    format!("home-card-{action}").into()
}
pub(crate) fn file_row_id(ix: usize) -> SharedString {
    format!("home-file-{ix}").into()
}
pub(crate) fn pin_id(ix: usize) -> SharedString {
    format!("home-pin-{ix}").into()
}
pub(crate) fn folder_row_id(ix: usize) -> SharedString {
    format!("home-folder-{ix}").into()
}
pub(crate) fn learn_id(key: &str) -> SharedString {
    format!("home-learn-{key}").into()
}

/// 실행 동안의 팁 상태(홈 탭을 닫았다 다시 열어도 이어진다 — SQLStudio 시작 탭처럼 저장하지 않는다).
#[derive(Clone, Copy, Default)]
struct TipState {
    offset: isize,
    hidden: bool,
}
impl Global for TipState {}

fn tip_state(cx: &App) -> TipState {
    cx.try_global::<TipState>().copied().unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn home_prefs(cx: &App) -> HomePrefs {
    lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.home.clone()).unwrap_or_default()
}

/// `[home]` 설정을 고친다.
pub(crate) fn update_home_prefs(cx: &mut App, f: impl Fn(&mut HomePrefs) + 'static) {
    lumi_shell::update_app_prefs::<Prefs>(cx, move |p| f(&mut p.home));
}

/// 홈 탭 본문.
pub(crate) struct HomeView {
    focus: FocusHandle,
}

impl HomeView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { focus: cx.focus_handle() }
    }

}

/// 홈 탭에 입력 초점(방향키·Tab 으로 첫 카드부터 옮긴다).
pub(crate) fn focus_home(home: &Entity<HomeView>, window: &mut Window, cx: &mut App) {
    let f = home.read(cx).focus.clone();
    f.focus(window, cx);
}

/// 명령 제목(말줄임표 뗌)과 지금 키맵의 첫 단축키(단축키 설정에서 바꾼 키 포함).
fn command_info(id: &str, cx: &App) -> Option<(String, Option<String>)> {
    let reg = ActionRegistry::global(cx);
    let spec = reg.get(id)?;
    let title = reg.title(id, lumi_i18n::global()).trim_end_matches("...").trim_end_matches('…').trim().to_string();
    let key = lumi_shell::keymap::effective_keystrokes(spec, &lumi_shell::keymap::current_overrides(cx)).into_iter().next();
    Some((title, key))
}

/// 명령을 보낸다(메뉴·팔레트와 같은 액션 — 초점 요소부터 앱까지 거친다).
fn run_command(id: &str, window: &mut Window, cx: &mut App) {
    if let Ok(action) = ActionRegistry::global(cx).build_action(id) {
        window.dispatch_action(action, cx);
    }
}

/// Enter·Space = 누르기.
fn activate_keys(f: impl Fn(&mut Window, &mut App) + 'static) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |ev, window, cx| {
        let key = ev.keystroke.key.as_str();
        if (key == "enter" || key == "space") && !ev.keystroke.modifiers.modified() {
            cx.stop_propagation();
            f(window, cx);
        }
    }
}

/// 최근 파일을 연다. 없는 파일은 알리기만 한다(드라이브가 돌아올 수 있다 — 목록에서 빼기는 문맥 메뉴).
pub(crate) fn open_recent_file(path: &str, window: &mut Window, cx: &mut App) {
    let p = PathBuf::from(path);
    if !md_studio_files::bundle::doc_exists(&p) {
        window.push_notification(Notification::warning(t!("home.missing_file", path = path.to_string())), cx);
        return;
    }
    if let Some(area) = AreaHandle::get(cx) {
        area.update(cx, |a, cx| a.open_paths(vec![p], window, cx));
    }
}

/// 최근 폴더를 탐색기에 연다.
fn open_recent_folder(path: &str, window: &mut Window, cx: &mut App) {
    let p = PathBuf::from(path);
    if !p.is_dir() {
        window.push_notification(Notification::warning(t!("home.missing_folder", path = path.to_string())), cx);
        return;
    }
    crate::explorer::add_folder(p, cx);
}

/// 최근 파일 목록에서 뺀다(고정도 푼다).
pub(crate) fn forget_file(path: &str, cx: &mut App) {
    let s = path.to_string();
    lumi_shell::update_app_prefs::<Prefs>(cx, move |p| {
        md_studio_files::recent::remove(&mut p.files.recent, &s);
        p.home.forget(&s);
    });
    // 파일 > 최근 파일 메뉴 이름도 다시
    cx.defer(lumi_shell::refresh_menus);
}

fn forget_folder(path: &str, cx: &mut App) {
    let s = path.to_string();
    lumi_shell::update_app_prefs::<Prefs>(cx, move |p| {
        md_studio_files::recent::remove(&mut p.files.recent_folders, &s);
    });
}

fn toggle_pin(path: &str, cx: &mut App) {
    let s = path.to_string();
    update_home_prefs(cx, move |h| {
        h.toggle_pin(&s);
    });
}

impl HomeView {
    fn shift_tip(&mut self, delta: isize, cx: &mut Context<Self>) {
        let mut s = tip_state(cx);
        s.offset += delta;
        cx.set_global(s);
        cx.notify();
    }

    fn hide_tip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut s = tip_state(cx);
        s.hidden = true;
        cx.set_global(s);
        // 닫은 버튼이 사라진다 — 초점을 홈으로 돌려 키보드가 길을 잃지 않게
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// 시작 카드.
    fn cards(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let (fg, bg, border, hover, ring, radius) =
            (cx.theme().foreground, cx.theme().background, cx.theme().border, cx.theme().list_hover, cx.theme().ring, cx.theme().radius);
        CARDS
            .iter()
            .filter_map(|&(id, icon)| {
                let (title, key) = command_info(id, cx)?;
                Some(
                    v_flex()
                        .id(card_id(id))
                        .debug_selector(move || card_id(id).to_string())
                        // 카드는 모두 같은 크기(키가 없는 카드도 키캡 자리를 둔다), 줄을 나눠 채운다
                        .flex_1()
                        .min_w(px(layout::scale(ui, 112.0)))
                        .h(px(layout::scale(ui, 84.0)))
                        .px(layout::row_pad_x(cx))
                        .py(layout::gap_md(cx))
                        .gap(layout::gap_sm(cx))
                        .rounded(radius)
                        .border_1()
                        .border_color(border)
                        .bg(bg)
                        .text_color(fg)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.border_color(ring))
                        .on_click(move |_, window, cx| run_command(id, window, cx))
                        .on_key_down(activate_keys(move |window, cx| run_command(id, window, cx)))
                        .child(chrome::icon(icon, IconSize::Large, cx))
                        .child(div().text_ui().truncate().child(title))
                        .child(div().h(layout::row_h(cx)).flex().items_center().children(key.map(|k| lumi_shell::keymap::keycaps_element(&k, cx))))
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// 최근 파일 한 줄(이름 + 폴더 두 줄, 고정 버튼, 문맥 메뉴).
    fn file_row(&self, ix: usize, row: FileRow, cx: &mut Context<Self>) -> AnyElement {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let (muted, hover, primary, ring) = (cx.theme().muted_foreground, cx.theme().list_hover, cx.theme().primary, cx.theme().ring);
        let path = row.path.clone();
        let exists = md_studio_files::bundle::doc_exists(std::path::Path::new(&path));
        let (name, dir) = model::split_file(&path);
        let dir_short = md_studio_files::recent::elide_middle(&dir, 56);
        let group: SharedString = format!("home-file-group-{ix}").into();
        let pinned = row.pinned;
        let tooltip = if exists { path.clone() } else { format!("{path}\n{}", t!("home.files.missing")) };
        let (p_click, p_key, p_pin, p_menu) = (path.clone(), path.clone(), path.clone(), path.clone());
        let icon = if md_studio_files::bundle::kind_of(std::path::Path::new(&path)) != md_studio_files::bundle::Kind::None {
            Lucide::Package
        } else {
            lumi_file_explorer::default_file_icon(&name)
        };
        h_flex()
            .id(file_row_id(ix))
            .debug_selector(move || file_row_id(ix).to_string())
            .group(group.clone())
            .h(px(layout::scale(ui, 40.0)))
            .w_full()
            .px(layout::row_pad_x(cx))
            .gap(layout::gap_icon(cx))
            .items_center()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_color(ring))
            // 없는 파일은 흐리게(누르면 알린다)
            .when(!exists, |d| d.opacity(0.55))
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(move |_, window, cx| open_recent_file(&p_click, window, cx))
            .on_key_down(activate_keys(move |window, cx| open_recent_file(&p_key, window, cx)))
            .child(chrome::icon(icon, IconSize::Large, cx).text_color(muted))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_ui().truncate().child(name))
                    .child(div().text_small().text_color(muted).truncate().child(dir_short)),
            )
            .child({
                // 고정 버튼: 고정이면 늘, 아니면 마우스를 올릴 때만 보인다
                let btn = chrome::icon_button(pin_id(ix), if pinned { Lucide::PinOff } else { Lucide::Pin }, IconSize::Small, cx)
                    .tooltip(if pinned { t!("home.unpin") } else { t!("home.pin") })
                    .on_click(cx.listener(move |_, _, _, cx| {
                        toggle_pin(&p_pin, cx);
                        cx.stop_propagation();
                        cx.notify();
                    }));
                let wrap = div().flex_none().debug_selector(move || pin_id(ix).to_string()).child(btn);
                if pinned { wrap.text_color(primary) } else { wrap.invisible().group_hover(group, |s| s.visible()) }
            })
            .context_menu(move |menu, _, _| {
                let (p_open, p_pin, p_copy, p_drop) = (p_menu.clone(), p_menu.clone(), p_menu.clone(), p_menu.clone());
                menu.item(PopupMenuItem::new(t!("home.menu.open")).on_click(move |_, window, cx| open_recent_file(&p_open, window, cx)))
                    .item(PopupMenuItem::new(if pinned { t!("home.unpin") } else { t!("home.pin") }).on_click(move |_, window, cx| {
                        toggle_pin(&p_pin, cx);
                        window.refresh();
                    }))
                    .item(PopupMenuItem::new(t!("home.menu.copy_path")).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(p_copy.clone()));
                    }))
                    .separator()
                    .item(PopupMenuItem::new(t!("home.menu.remove")).on_click(move |_, window, cx| {
                        forget_file(&p_drop, cx);
                        window.refresh();
                    }))
            })
            .into_any_element()
    }

    /// 최근 폴더 한 줄.
    fn folder_row(&self, ix: usize, path: String, cx: &mut Context<Self>) -> AnyElement {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let (muted, hover, ring) = (cx.theme().muted_foreground, cx.theme().list_hover, cx.theme().ring);
        let exists = std::path::Path::new(&path).is_dir();
        let (name, dir) = model::split_file(&path);
        let dir_short = md_studio_files::recent::elide_middle(&dir, 56);
        let tooltip = if exists { path.clone() } else { format!("{path}\n{}", t!("home.folders.missing")) };
        let (p_click, p_key, p_menu) = (path.clone(), path.clone(), path.clone());
        h_flex()
            .id(folder_row_id(ix))
            .debug_selector(move || folder_row_id(ix).to_string())
            .h(px(layout::scale(ui, 40.0)))
            .w_full()
            .px(layout::row_pad_x(cx))
            .gap(layout::gap_icon(cx))
            .items_center()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_color(ring))
            .when(!exists, |d| d.opacity(0.55))
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(move |_, window, cx| open_recent_folder(&p_click, window, cx))
            .on_key_down(activate_keys(move |window, cx| open_recent_folder(&p_key, window, cx)))
            .child(chrome::icon(Lucide::Folder, IconSize::Large, cx).text_color(muted))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_ui().truncate().child(name))
                    .child(div().text_small().text_color(muted).truncate().child(dir_short)),
            )
            .context_menu(move |menu, _, _| {
                let (p_open, p_copy, p_drop) = (p_menu.clone(), p_menu.clone(), p_menu.clone());
                menu.item(PopupMenuItem::new(t!("home.menu.open")).on_click(move |_, window, cx| open_recent_folder(&p_open, window, cx)))
                    .item(PopupMenuItem::new(t!("home.menu.copy_path")).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(p_copy.clone()));
                    }))
                    .separator()
                    .item(PopupMenuItem::new(t!("home.menu.remove")).on_click(move |_, window, cx| {
                        forget_folder(&p_drop, cx);
                        window.refresh();
                    }))
            })
            .into_any_element()
    }

    /// 배우기 줄.
    fn learn(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (muted, hover, ring, radius) = (cx.theme().muted_foreground, cx.theme().list_hover, cx.theme().ring, cx.theme().radius);
        LEARN
            .iter()
            .filter_map(|&item| {
                let (key_id, icon, title, keys): (&'static str, Lucide, String, Option<String>) = match item {
                    Learn::Command(id, icon) => {
                        let (title, key) = command_info(id, cx)?;
                        (id, icon, title, key)
                    }
                    Learn::McpSettings => ("mcp", Lucide::Plug, t!("home.learn.mcp"), None),
                    Learn::Tutorials => ("tutorials", Lucide::GraduationCap, t!("home.learn.tutorials"), None),
                };
                let run = move |window: &mut Window, cx: &mut App| match item {
                    Learn::Command(id, _) => run_command(id, window, cx),
                    Learn::McpSettings => crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Mcp, window, cx),
                    Learn::Tutorials => crate::ext::help::open_named(crate::ext::help::TUTORIALS_PAGE, window, cx),
                };
                Some(
                    h_flex()
                        .id(learn_id(key_id))
                        .debug_selector(move || learn_id(key_id).to_string())
                        .gap(layout::gap_icon(cx))
                        .items_center()
                        .px(layout::pad_x(cx))
                        .h(layout::control_row_h(cx))
                        .rounded(radius)
                        .border_1()
                        .border_color(transparent_black())
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(move |s| s.border_color(ring))
                        .on_click(move |_, window, cx| run(window, cx))
                        .on_key_down(activate_keys(run))
                        .child(chrome::icon(icon, IconSize::Medium, cx).text_color(muted))
                        .child(div().text_ui().child(title))
                        .children(keys.map(|k| lumi_shell::keymap::keycaps_element(&k, cx)))
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// 팁 카드: 머리 줄 [전구 오늘의 팁 …  이전 다음 닫기] + 본문.
    fn tip(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let n = model::tip_index(model::today(), tip_state(cx).offset);
        let key = TIPS
            .get(n)
            .and_then(|id| command_info(id, cx))
            .map(|(title, key)| key.map(|k| lumi_shell::keymap::display(&k)).unwrap_or(title))
            .unwrap_or_default();
        v_flex()
            .id("home-tip")
            .debug_selector(|| "home-tip".to_string())
            .gap(layout::gap_xs(cx))
            .px(layout::pad_x(cx))
            .py(layout::gap_sm(cx))
            .border_1()
            .border_color(chrome::line_color(chrome::Line::Between, cx))
            .rounded(cx.theme().radius)
            .text_ui()
            .child(
                h_flex()
                    .gap(layout::gap_icon(cx))
                    .items_center()
                    .text_color(muted)
                    .child(chrome::icon(Lucide::Lightbulb, IconSize::Medium, cx))
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(t!("home.tip.title")))
                    .child(
                        div().debug_selector(|| "home-tip-prev".to_string()).child(
                            chrome::icon_button("home-tip-prev", Lucide::ChevronLeft, IconSize::Small, cx)
                                .tooltip(t!("home.tip.prev"))
                                .on_click(cx.listener(|v, _, _, cx| v.shift_tip(-1, cx))),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "home-tip-next".to_string()).child(
                            chrome::icon_button("home-tip-next", Lucide::ChevronRight, IconSize::Small, cx)
                                .tooltip(t!("home.tip.next"))
                                .on_click(cx.listener(|v, _, _, cx| v.shift_tip(1, cx))),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "home-tip-close".to_string()).child(
                            chrome::icon_button("home-tip-close", Lucide::X, IconSize::Small, cx)
                                .tooltip(t!("home.tip.close"))
                                .on_click(cx.listener(|v, _, window, cx| v.hide_tip(window, cx))),
                        ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "home-tip-text".to_string())
                    .text_color(cx.theme().foreground)
                    .child(t!(&format!("home.tip.{n}"), key = key)),
            )
            .into_any_element()
    }
}

impl Focusable for HomeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for HomeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let muted = cx.theme().muted_foreground;
        let p = lumi_shell::app_prefs::<Prefs>(cx).cloned().unwrap_or_default();
        // 최근 목록 전부(20개, 파일 > 최근 파일 메뉴는 설정한 수만) — 처음 10개, 나머지는 「더 보기」
        let recent: Vec<String> = p.files.recent.iter().take(md_studio_files::recent::MAX_RECENT).cloned().collect();
        let rows = model::file_rows(&recent, &p.home.pinned);
        let total_files = rows.len();
        let folders = model::folder_rows(&p.files.recent_folders, &p.files.roots);

        let cards = self.cards(cx);
        let file_items: Vec<AnyElement> = rows.into_iter().enumerate().map(|(ix, r)| self.file_row(ix, r, cx)).collect();
        let folder_items: Vec<AnyElement> = folders.into_iter().enumerate().map(|(ix, f)| self.folder_row(ix, f, cx)).collect();
        let learn = self.learn(cx);
        let tip = (!tip_state(cx).hidden).then(|| self.tip(cx));
        let pad = layout::row_pad_x(cx);

        let files_body: AnyElement = if total_files == 0 {
            div().id("home-no-files").debug_selector(|| "home-no-files".to_string()).py(pad).text_ui().text_color(muted).child(t!("home.files.empty")).into_any_element()
        } else {
            v_flex().id("home-files-list").flex_1().min_h_0().overflow_y_scrollbar().children(file_items)
                .into_any_element()
        };
        let folders_body: AnyElement = if folder_items.is_empty() {
            div().id("home-no-folders").debug_selector(|| "home-no-folders".to_string()).py(pad).text_ui().text_color(muted).child(t!("home.folders.empty")).into_any_element()
        } else {
            v_flex().id("home-folders-list").flex_1().min_h_0().overflow_y_scrollbar().children(folder_items).into_any_element()
        };

        let section = |text: String, cx: &App| chrome::section_title(text, cx).pb(layout::gap_sm(cx));
        // 묶음마다 테두리 카드(컨트롤 반지름, 안쪽 여백) — SQLStudio 시작 탭과 같은 구획
        let line = chrome::line_color(chrome::Line::Between, cx);
        let radius = cx.theme().radius;
        let pad_in = layout::pad_x(cx);
        let group_bg = cx.theme().background;
        let group = move |id: &'static str| v_flex().min_h_0().id(id).debug_selector(move || id.to_string()).border_1().border_color(line).rounded(radius).p(pad_in).bg(group_bg);
        // 한 열 최소 폭: 둘이 나란히 들어가지 않으면 줄을 바꿔 한 열로
        let col_min = px(layout::scale(ui, 300.0));
        let wide_gap = px(layout::scale(ui, 24.0));

        // 창 높이를 꽉 채우고, 남는 높이는 최근 파일·폴더 묶음이 가져간다(목록은 묶음 안에서만 굴러간다). 창이 너무 낮으면 바깥이 굴러간다.
        let page = v_flex()
            .w_full()
            .h_full()
            .min_h(px(layout::scale(ui, 600.0)))
            .max_w(px(layout::scale(ui, 820.0)))
            .px(pad)
            .py(px(layout::scale(ui, 32.0)))
            .gap(wide_gap)
            .child(
                v_flex()
                    .gap(layout::gap_sm(cx))
                    .child(div().text_size(lumi_theme::heading_font_size(cx)).font_weight(FontWeight::SEMIBOLD).child(crate::APP_NAME))
                    .child(div().text_ui().text_color(muted).child(t!("home.subtitle"))),
            )
            .child(
                v_flex()
                    .gap(layout::gap_sm(cx))
                    .child(section(t!("home.start.title"), cx))
                    .child(h_flex().id("home-cards").debug_selector(|| "home-cards".to_string()).flex_wrap().gap(layout::gap_md(cx)).children(cards)),
            )
            .child(
                // 나란히 놓이면 두 묶음이 같은 높이(SQLStudio 시작 탭과 같다)
                h_flex()
                    .flex_wrap()
                    .items_stretch()
                    .flex_1()
                    .min_h(px(layout::scale(ui, 120.0)))
                    .gap(wide_gap)
                    .child(group("home-group-files").flex_1().min_w(col_min).child(section(t!("home.files.title"), cx)).child(files_body))
                    .child(group("home-group-folders").flex_1().min_w(col_min).child(section(t!("home.folders.title"), cx)).child(folders_body)),
            )
            .child(group("home-group-learn").child(section(t!("home.learn.title"), cx)).child(h_flex().flex_wrap().gap(layout::gap_sm(cx)).children(learn)))
            .children(tip);

        div()
            .id("home-page")
            .debug_selector(|| "home-page".to_string())
            .key_context("MdHome")
            .track_focus(&self.focus)
            // 묶음: 홈에 초점이 있을 때 Tab·↓ 가 창의 첫 칸이 아니라 홈의 첫 카드로 간다
            .tab_group()
            .size_full()
            .bg(cx.theme().background)
            // 방향키로도 옮긴다(Tab 순서와 같다) — 목록·카드를 화살표로 훑는다
            .on_key_down(|ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.modifiers.modified() {
                    return;
                }
                match ev.keystroke.key.as_str() {
                    "down" | "right" => {
                        window.focus_next(cx);
                        cx.stop_propagation();
                    }
                    "up" | "left" => {
                        window.focus_prev(cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .overflow_y_scrollbar()
            .child(h_flex().w_full().h_full().justify_center().items_stretch().child(page))
    }
}

/// 명령 등록: 보기 > 홈(`view.home`). 자리는 화면 막대 묶음(활동 바·상태 표시줄) 앞 — 보기 맨 위는 「보기 형태 ▸」(docs/79 메뉴 검토).
///
/// 단축키 Alt+Home: 브라우저의 「홈 페이지로」(Windows·Linux 의 Alt+Home)와 같은 뜻이라 외우기 쉽고, 앱·셸·포크 편집기
/// 어디에도 묶이지 않았다(편집기의 Home 계열은 Home·Shift+Home·Ctrl+Home·Alt+Shift+Home 이다). 메뉴 접근 키는 H.
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("view.home", ShowHome).icon(Lucide::House).key("alt-home").menu(menus::VIEW, 245))
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ShowHome, cx| {
        let Some(area) = AreaHandle::get(cx) else { return };
        crate::with_window(cx, move |window, cx| area.update(cx, |a, cx| a.show_home(true, window, cx)));
    });
}
