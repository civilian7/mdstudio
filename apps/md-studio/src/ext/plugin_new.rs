//! 「새 플러그인」 대화상자(2026-11-14, 사용자 「새 플러그인을 만들 때 초기 입력을 좀 더 꼼꼼하게 받을 것」).
//! 매니저 위 도구 줄 [+]·명령 팔레트(`NewScript`)가 연다. 예전에는 이름 칸 하나뿐이었다.
//!
//! - 칸: 이름(필수) · ID(이름에서 제안, 직접 고치면 제안을 멈춘다 — 비우면 다시 제안) · 한 줄 설명 · 그룹(드롭다운 + 「새 그룹...」) ·
//!   버전(기본 1.0.0) · 만든 사람(설정 `[scripts] author` 에 마지막 입력을 기억) · 시작 틀 5종(드롭다운, 고르면 권한 기본값이 바뀐다) ·
//!   권한 체크 상자(매니저 배지와 같은 이름, 경고 색 권한은 아래 경고 줄) · 인터넷 접속(체크하면 접속할 곳 칸) · 자동 실행 이벤트 ·
//!   저장 위치(읽기 전용 + 폴더 열기 칩) · 머리 주석 미리 보기(값을 바꿀 때마다).
//! - 규칙(ID 제안·검사·머리 주석·시작 틀 본문)은 툴킷 독립 `md_studio_scripts::newplugin`.
//! - [만들기](Enter 와 같은 길)는 검사를 지나야 눌린다 — 못 지나면 단추가 흐리고 까닭이 한 줄 보인다. 만들면 파일 → 실행 허락(이 앱에서
//!   만든 것) → 매니저에서 고르기 → 코드 탭으로 연다(예전과 같은 흐름).
//! - [AI로 만들기](왼쪽): 이 입력(이름·ID·설명·시작 틀·문서 권한·접속할 곳)을 AI 채팅의 요청 칸에 채워 넘긴다(보내기는 사람이).

use std::path::PathBuf;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_script::Level;
use lumi_shell::chrome;
use lumi_shell::dialog_kit::{self, DialogWidth, FormSubmit, LabelWidth};
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;
use md_studio_scripts::newplugin::{self, IdProblem, NewPlugin, Starter};

use crate::ext::ext_prefs::{ext, update_ext};
use crate::ext::{scripts_slots, scripts_ui};

/// 권한 체크 상자: (권한 이름, 문구 키, 경고 색). 차례는 `md_studio_scripts::PERMISSIONS` 와 같다. 이름은 「플러그인 정보」 창(글·문서)과
/// 매니저 배지(나머지)의 문구를 그대로 쓴다. 경고 색 = 매니저 배지가 경고 색인 것(`scripts_ui::perm_badges`).
const PERMS: [(&str, &str, bool); 10] = [
    ("text.read", "plughdr.p_text_read", false),
    ("text.write", "plughdr.p_text_write", false),
    ("document.read", "plughdr.p_doc_read", true),
    ("document.write", "plughdr.p_doc_write", true),
    ("app.read", "scripthost.perm_app", false),
    ("app.commands", "scripthost.perm_commands", true),
    ("ui.status", "scripthost.perm_status", false),
    ("storage", "plug.perm_storage", false),
    ("workspace.read", "plug.perm_ws_read", false),
    ("workspace.write", "plug.perm_ws_write", true),
];

/// 이벤트 체크 상자: (이벤트, 문구 키). 차례는 `md_studio_scripts::EVENTS` 와 같다.
const EVENTS: [(&str, &str); 3] = [("document.saved", "plugnew.ev_saved"), ("document.opened", "plugnew.ev_opened"), ("document.closed", "plugnew.ev_closed")];

/// AI 가 만드는 플러그인이 받을 수 있는 권한(`md_studio_scripts::author` 의 검사와 같다).
const AI_PERMS: [&str; 4] = ["text.read", "text.write", "document.read", "document.write"];

pub(crate) struct NewPluginForm {
    name: Entity<InputState>,
    id: Entity<InputState>,
    summary: Entity<InputState>,
    new_group: Entity<InputState>,
    version: Entity<InputState>,
    author: Entity<InputState>,
    network: Entity<InputState>,
    /// 고를 수 있는 그룹(맨 앞이 기본 「내 플러그인」).
    groups: Vec<String>,
    /// 고른 그룹. `None` = 새 그룹(입력 칸).
    group: Option<String>,
    starter: Starter,
    perms: [bool; 10],
    internet: bool,
    events: [bool; 3],
    /// ID 를 사람이 고쳤다(이름에서 다시 제안하지 않는다). ID 를 비우면 풀린다.
    id_edited: bool,
    /// 내 플러그인 폴더.
    root: PathBuf,
    /// 이미 쓰는 ID(기본 플러그인·숨긴 것·가린 것 포함).
    taken: Vec<String>,
    submit: FormSubmit,
    /// 파일을 쓰지 못한 까닭(디스크 오류 등).
    failed: Option<String>,
    _subs: Vec<Subscription>,
}

/// 화면 언어가 한국어인가(만드는 파일의 주석·메시지 언어).
fn korean() -> bool {
    lumi_i18n::global().locale().to_lowercase().starts_with("ko")
}

/// 연다(매니저 [+]·명령 팔레트).
pub(crate) fn open(window: &mut Window, cx: &mut App) {
    let dialog = dialog_kit::form_dialog("HelpScripts", || t!("plugnew.title").into()).width(DialogWidth::M);
    let submit = dialog.submitter();
    let form = cx.new(|cx| NewPluginForm::new(submit, window, cx));
    #[cfg(test)]
    cx.set_global(Probe(form.downgrade()));
    let weak = form.downgrade();
    let first = form.read(cx).name.read(cx).focus_handle(cx);
    dialog
        .initial_focus(first)
        .on_submit(move |window, cx| weak.update(cx, |f, cx| f.create(window, cx)).unwrap_or(true))
        .open(window, cx, move |d, _, _| d.child(form.clone()));
}

impl NewPluginForm {
    fn new(submit: FormSubmit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = |v: String, ph: String, window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(v));
        let default_group = t!("plugnew.group_default");
        let mut groups = vec![default_group.clone()];
        let entries = scripts_ui::discover_all(cx);
        // 내 플러그인 그룹 → 기본 플러그인 그룹(찾은 차례)
        for e in entries.iter().filter(|e| !e.builtin).chain(entries.iter().filter(|e| e.builtin)) {
            let g = crate::ext::plugin_manager::group_of(e, cx);
            if !g.is_empty() && !groups.contains(&g) {
                groups.push(g);
            }
        }
        let taken = scripts_ui::discover_raw(cx).iter().filter_map(|e| e.found.manifest.as_ref().ok().map(|m| m.id.clone())).collect();
        let starter = Starter::default();
        let mut perms = [false; 10];
        for (i, (p, _, _)) in PERMS.iter().enumerate() {
            perms[i] = starter.permissions().contains(p);
        }
        let name = line(String::new(), t!("plugnew.name_ph"), window, cx);
        let id = line(String::new(), t!("plugnew.id_ph"), window, cx);
        let mut subs = vec![
            cx.subscribe_in(&name, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Change) {
                    if !this.id_edited {
                        let s = newplugin::suggest_id(&this.name.read(cx).value());
                        this.id.update(cx, |st, cx| st.set_value(s, window, cx));
                    }
                    this.failed = None;
                    cx.notify();
                }
            }),
            cx.subscribe_in(&id, window, |this: &mut Self, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.id_edited = !this.id.read(cx).value().is_empty();
                    this.failed = None;
                    cx.notify();
                }
            }),
        ];
        let summary = line(String::new(), t!("plugnew.summary_ph"), window, cx);
        let new_group = line(String::new(), t!("plugnew.group_new_ph"), window, cx);
        let version = line("1.0.0".into(), "1.0.0".into(), window, cx);
        let author = line(ext(cx).scripts.author, String::new(), window, cx);
        let network = line(String::new(), t!("plugnew.network_ph"), window, cx);
        for input in [&summary, &new_group, &version, &author, &network] {
            subs.push(cx.subscribe_in(input, window, |this: &mut Self, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.failed = None;
                    cx.notify();
                }
            }));
        }
        Self {
            name,
            id,
            summary,
            new_group,
            version,
            author,
            network,
            group: Some(default_group),
            groups,
            starter,
            perms,
            internet: false,
            events: [false; 3],
            id_edited: false,
            root: scripts_ui::folder(cx),
            taken,
            submit,
            failed: None,
            _subs: subs,
        }
    }

    fn text(e: &Entity<InputState>, cx: &App) -> String {
        e.read(cx).value().trim().to_string()
    }

    /// 지금 칸들의 값.
    fn value(&self, cx: &App) -> NewPlugin {
        let group = match &self.group {
            Some(g) => g.clone(),
            None => Self::text(&self.new_group, cx),
        };
        NewPlugin {
            name: Self::text(&self.name, cx),
            id: Self::text(&self.id, cx),
            summary: Self::text(&self.summary, cx),
            group,
            version: Self::text(&self.version, cx),
            author: Self::text(&self.author, cx),
            starter: self.starter,
            permissions: PERMS.iter().zip(self.perms).filter(|(_, on)| *on).map(|((p, _, _), _)| p.to_string()).collect(),
            network: if self.internet { Self::text(&self.network, cx) } else { String::new() },
            events: EVENTS.iter().zip(self.events).filter(|(_, on)| *on).map(|((e, _), _)| e.to_string()).collect(),
        }
    }

    /// ID 칸의 문제(이름도 ID 도 비어 있으면 아직 묻지 않는다).
    fn id_problem(&self, p: &NewPlugin) -> Option<String> {
        let problem = newplugin::check_id(&p.id, &self.taken, &self.root).err()?;
        Some(match problem {
            IdProblem::Empty if p.name.is_empty() => return None,
            IdProblem::Empty => t!("plugnew.id_empty"),
            IdProblem::BadChars => t!("plugnew.id_chars"),
            IdProblem::TooLong => t!("plugnew.id_long"),
            IdProblem::Reserved => t!("plugnew.id_reserved", id = p.id.clone()),
            IdProblem::Taken => t!("plugnew.id_taken", id = p.id.clone()),
            IdProblem::FileExists => t!("plugnew.id_file", file = format!("{}.js", p.id)),
        })
    }

    /// ID 밖의 첫 문제: (까닭, 오류인가 — 이름이 비었을 때는 안내 글).
    fn other_problem(&self, p: &NewPlugin) -> Option<(String, bool)> {
        if p.name.is_empty() {
            return Some((t!("plugnew.need_name"), false));
        }
        if self.group.is_none() && p.group.is_empty() {
            return Some((t!("plugnew.group_empty"), true));
        }
        if !newplugin::version_ok(&p.version) {
            return Some((t!("plugnew.version_bad"), true));
        }
        if self.internet && p.network.is_empty() {
            return Some((t!("plugnew.network_empty"), true));
        }
        if let Err(e) = newplugin::manifest(p, korean()) {
            return Some((t!("plugnew.invalid", error = e), true));
        }
        self.failed.clone().map(|f| (f, true))
    }

    fn ready(&self, cx: &App) -> bool {
        let p = self.value(cx);
        self.id_problem(&p).is_none() && !p.id.is_empty() && self.other_problem(&p).is_none()
    }

    /// [만들기]·Enter: 파일을 만들고 매니저·코드 탭으로. 검사를 못 지나면 닫지 않는다.
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.failed = None;
        if !self.ready(cx) {
            cx.notify();
            return false;
        }
        let p = self.value(cx);
        match newplugin::create(&self.root, &p, &self.taken, korean()) {
            Ok(path) => {
                // 이 앱에서 만든 것은 사용자가 만든 것 — 실행을 허락해 둔다(예전 흐름과 같다)
                scripts_ui::trust_dir(&path, cx);
                if ext(cx).scripts.author != p.author {
                    let a = p.author.clone();
                    update_ext(cx, move |e| e.scripts.author = a.clone());
                }
                scripts_ui::log(cx, Level::Info, t!("scriptmgr.created", path = path.display().to_string()));
                scripts_slots::refresh(cx);
                window.defer(cx, move |window, cx| {
                    crate::ext::plugin_manager::show(Some(&path), cx);
                    crate::ext::plugin_bench::open_code(&path, window, cx);
                });
                true
            }
            Err(e) => {
                self.failed = Some(t!("plugnew.invalid", error = e));
                cx.notify();
                false
            }
        }
    }

    /// AI 채팅에 넘길 요청 글.
    fn ai_request(&self, cx: &App) -> String {
        let p = self.value(cx);
        let mut lines = vec![t!("plugnew.ai_req_head", name = if p.name.is_empty() { p.id.clone() } else { p.name.clone() })];
        if !p.id.is_empty() {
            lines.push(t!("plugnew.ai_req_id", id = p.id.clone()));
        }
        lines.push(t!("plugnew.ai_req_starter", starter = t!(&format!("plugnew.starter_{}", p.starter.key()))));
        if !p.summary.is_empty() {
            lines.push(t!("plugnew.ai_req_what", text = p.summary.clone()));
        }
        let perms: Vec<&str> = p.permissions.iter().map(String::as_str).filter(|x| AI_PERMS.contains(x)).collect();
        if !perms.is_empty() {
            lines.push(t!("plugnew.ai_req_perms", perms = perms.join(" ")));
        }
        if !p.network.is_empty() && p.network != "*" {
            lines.push(t!("plugnew.ai_req_net", hosts = p.network.clone()));
        }
        lines.join("\n")
    }

    fn set_starter(&mut self, s: Starter, cx: &mut Context<Self>) {
        self.starter = s;
        for (i, (p, _, _)) in PERMS.iter().enumerate() {
            self.perms[i] = s.permissions().contains(p);
        }
        cx.notify();
    }

    fn pick_group(&mut self, g: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let new = g.is_none();
        self.group = g;
        if new {
            self.new_group.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }
}

impl Render for NewPluginForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let w = LabelWidth::Short;
        let gap = dialog_kit::row_gap(cx);
        let me = cx.weak_entity();
        let p = self.value(cx);
        let id_problem = self.id_problem(&p);
        let other = self.other_problem(&p);
        let ready = id_problem.is_none() && !p.id.is_empty() && other.is_none();

        // 그룹: 드롭다운(있는 그룹 + 새 그룹...) — 새 그룹이면 옆에 이름 칸
        let group_label = self.group.clone().unwrap_or_else(|| t!("plugnew.group_new"));
        let (groups, current, m) = (self.groups.clone(), self.group.clone(), me.clone());
        let group_pick = Button::new("plugnew-group").small().outline().w_full().label(group_label).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
            for g in groups.clone() {
                let m = m.clone();
                let checked = current.as_deref() == Some(g.as_str());
                menu = menu.item(PopupMenuItem::new(g.clone()).checked(checked).on_click(move |_, window, cx| {
                    let g = g.clone();
                    let _ = m.update(cx, |v, cx| v.pick_group(Some(g), window, cx));
                }));
            }
            let m = m.clone();
            menu.separator().item(PopupMenuItem::new(t!("plugnew.group_new")).checked(current.is_none()).on_click(move |_, window, cx| {
                let _ = m.update(cx, |v, cx| v.pick_group(None, window, cx));
            }))
        });
        let group_row = h_flex()
            .w_full()
            .gap(layout::gap_md(cx))
            .child(div().flex_1().min_w_0().child(group_pick))
            .when(self.group.is_none(), |r| r.child(div().flex_1().min_w_0().child(Input::new(&self.new_group).small())));

        // 시작 틀 드롭다운
        let (starter, m) = (self.starter, me.clone());
        let starter_pick = Button::new("plugnew-starter").small()
            .outline()
            .w_full()
            .label(t!(&format!("plugnew.starter_{}", starter.key())))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for s in Starter::ALL {
                    let m = m.clone();
                    menu = menu.item(PopupMenuItem::new(t!(&format!("plugnew.starter_{}", s.key()))).checked(s == starter).on_click(move |_, _, cx| {
                        let _ = m.update(cx, |v, cx| v.set_starter(s, cx));
                    }));
                }
                menu
            });

        // 권한 체크 상자(+ 인터넷 접속)
        let perms = h_flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_1()
            .children(PERMS.iter().enumerate().map(|(i, (_, key, _))| {
                Checkbox::new(("plugnew-perm", i)).small().label(t!(*key)).checked(self.perms[i]).on_click(cx.listener(move |v, on: &bool, _, cx| {
                    v.perms[i] = *on;
                    cx.notify();
                }))
            }))
            .child(Checkbox::new("plugnew-net").small().label(t!("scriptmgr.perm_net")).checked(self.internet).on_click(cx.listener(|v, on: &bool, window, cx| {
                v.internet = *on;
                if *on {
                    v.network.update(cx, |s, cx| s.focus(window, cx));
                }
                cx.notify();
            })));
        // 경고 색 권한(매니저 배지와 같은 이름)
        let mut risky: Vec<String> = PERMS.iter().zip(self.perms).filter(|((_, _, warn), on)| *warn && *on).map(|((_, key, _), _)| t!(*key)).collect();
        if self.internet {
            risky.push(t!("scriptmgr.perm_net"));
        }
        // 시작 틀이 쓰는데 뺀 권한
        let missing: Vec<String> =
            PERMS.iter().zip(self.perms).filter(|((p, _, _), on)| !*on && self.starter.permissions().contains(p)).map(|((_, key, _), _)| t!(*key)).collect();
        let events = h_flex().flex_wrap().gap_x_4().gap_y_1().children(EVENTS.iter().enumerate().map(|(i, (_, key))| {
            Checkbox::new(("plugnew-ev", i)).small().label(t!(*key)).checked(self.events[i]).on_click(cx.listener(move |v, on: &bool, _, cx| {
                v.events[i] = *on;
                cx.notify();
            }))
        }));

        // 저장 위치: 읽기 전용 + 폴더 열기
        let root = self.root.clone();
        let file = if p.id.is_empty() { self.root.display().to_string() } else { self.root.join(format!("{}.js", p.id)).display().to_string() };
        let location = h_flex()
            .w_full()
            .gap(layout::gap_md(cx))
            .items_center()
            .child(div().flex_1().min_w_0().truncate().text_ui().text_color(cx.theme().muted_foreground).child(file))
            .child(chrome::chip("plugnew-folder").icon(Lucide::FolderOpen).label(t!("plugnew.open_folder")).build(cx).on_click(move |_, _, cx| {
                let _ = std::fs::create_dir_all(&root);
                cx.open_with_system(&root);
            }));

        // 머리 주석 미리 보기(읽기 전용 · 고정폭 · 높이 상한)
        let preview_text = newplugin::header_text(&p, korean());
        let mono = lumi_theme::mono_font_size(cx);
        let preview = div()
            .id("plugnew-preview")
            .debug_selector(|| "plugnew-preview".into())
            .w_full()
            .max_h(mono * 12.)
            .overflow_y_scrollbar()
            .border_1()
            .border_color(chrome::line_color(chrome::Line::Inner, cx))
            .bg(cx.theme().muted)
            .px(layout::gap_md(cx))
            .py(layout::gap_sm(cx))
            .font_family(lumi_theme::mono_font_family(cx))
            .text_size(lumi_theme::mono_font_size(cx))
            .children(preview_text.lines().map(|l| div().truncate().child(if l.is_empty() { " ".to_string() } else { l.to_string() })).collect::<Vec<_>>());

        let fields = v_flex()
            .gap(gap)
            .child(dialog_kit::field_row(t!("plugnew.name"), w, Input::new(&self.name).small(), cx))
            .child(dialog_kit::field_row(t!("plugnew.id"), w, Input::new(&self.id).small(), cx))
            .when_some(id_problem.clone(), |d, e| d.child(dialog_kit::field_row("", w, dialog_kit::error_text(e, cx).debug_selector(|| "plugnew-id-error".into()), cx)))
            .child(dialog_kit::field_row(t!("plugnew.summary"), w, Input::new(&self.summary).small(), cx))
            .child(dialog_kit::field_row(t!("plugnew.group"), w, group_row, cx))
            .child(
                h_flex()
                    .w_full()
                    .gap(dialog_kit::group_gap(cx))
                    .child(div().flex_1().min_w_0().child(dialog_kit::field_row(t!("plugnew.version"), w, Input::new(&self.version).small(), cx)))
                    .child(div().flex_1().min_w_0().child(dialog_kit::field_row(t!("plugnew.author"), w, Input::new(&self.author).small(), cx))),
            )
            .child(dialog_kit::section(t!("plugnew.sec_starter"), cx))
            .child(dialog_kit::field_row(t!("plugnew.starter"), w, starter_pick, cx))
            .child(dialog_kit::field_row("", w, dialog_kit::hint_text(t!(&format!("plugnew.starter_{}_hint", self.starter.key())), cx), cx))
            .child(dialog_kit::section(t!("plugnew.sec_access"), cx))
            .child(dialog_kit::field_row_top(t!("plugnew.permissions"), w, perms, cx))
            .when(self.internet, |d| d.child(dialog_kit::field_row(t!("plugnew.network"), w, Input::new(&self.network).small(), cx)))
            .when(!risky.is_empty(), |d| d.child(dialog_kit::field_row("", w, dialog_kit::warn_text(t!("plugnew.risky", items = risky.join(" · ")), cx).debug_selector(|| "plugnew-risky".into()), cx)))
            .when(!missing.is_empty(), |d| d.child(dialog_kit::field_row("", w, dialog_kit::warn_text(t!("plugnew.missing", perms = missing.join(" · ")), cx), cx)))
            .child(dialog_kit::field_row_top(t!("plugnew.events"), w, events, cx))
            .when(self.events.iter().any(|e| *e), |d| d.child(dialog_kit::field_row("", w, dialog_kit::warn_text(t!("plugnew.events_warn"), cx).debug_selector(|| "plugnew-events-warn".into()), cx)))
            .child(dialog_kit::section(t!("plugnew.sec_file"), cx))
            .child(dialog_kit::field_row(t!("plugnew.location"), w, location, cx))
            .child(dialog_kit::field_row_top(t!("plugnew.preview"), w, preview, cx));

        // 값이 많아 창이 낮으면 칸 영역만 굴린다(포커스 링이 잘리지 않게 사방 여유, 옆 여유는 바깥으로 빼 줄을 맞춘다)
        let room = layout::FOCUS_RING_ROOM;
        let scroll = div()
            .id("plugnew-scroll")
            .debug_selector(|| "plugnew-scroll".into())
            .w_full()
            .max_h(window.viewport_size().height * 0.62)
            .overflow_y_scrollbar()
            .mx(-room)
            .p(room)
            .child(fields);

        let ai_me = me.clone();
        let ai = Button::new("plugnew-ai").outline().icon(Lucide::Sparkles).label(t!("plugnew.ai")).tooltip(t!("plugnew.ai_tip")).on_click(move |_, window, cx| {
            let Some(req) = ai_me.upgrade().map(|f| f.read(cx).ai_request(cx)) else { return };
            window.close_dialog(cx);
            window.defer(cx, move |window, cx| crate::ext::scripts_author::start_with_request(req, window, cx));
        });
        v_flex()
            .id("plugnew")
            .debug_selector(|| "plugnew".into())
            .gap(gap)
            .child(scroll)
            .when_some(other.filter(|_| id_problem.is_none()), |d, (why, error)| {
                d.child(if error { dialog_kit::error_text(why, cx) } else { dialog_kit::hint_text(why, cx) }.debug_selector(|| "plugnew-why".into()))
            })
            .child(
                dialog_kit::button_row_with_left(ai, cx)
                    .ok(self.submit.button("plugnew-ok", t!("plugnew.create")).disabled(!ready))
                    .cancel(dialog_kit::cancel_button("plugnew-cancel")),
            )
    }
}

#[cfg(test)]
struct Probe(WeakEntity<NewPluginForm>);
#[cfg(test)]
impl Global for Probe {}

/// 시험: 지금 열린(마지막으로 연) 대화상자의 양식.
#[cfg(test)]
pub(crate) fn form_for_test(cx: &App) -> Option<Entity<NewPluginForm>> {
    cx.try_global::<Probe>().and_then(|p| p.0.upgrade())
}

#[cfg(test)]
impl NewPluginForm {
    /// (이름, ID, 그룹, [만들기]가 눌리나, ID 오류, 그 밖의 까닭).
    pub(crate) fn state_for_test(&self, cx: &App) -> (String, String, String, bool, Option<String>, Option<String>) {
        let p = self.value(cx);
        let id = self.id_problem(&p);
        let other = self.other_problem(&p).map(|o| o.0);
        (p.name.clone(), p.id.clone(), p.group.clone(), self.ready(cx), id, other)
    }

    pub(crate) fn groups_for_test(&self) -> Vec<String> {
        self.groups.clone()
    }

    pub(crate) fn pick_group_for_test(&mut self, g: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_group(g, window, cx);
    }

    pub(crate) fn set_starter_for_test(&mut self, s: Starter, cx: &mut Context<Self>) {
        self.set_starter(s, cx);
    }

    pub(crate) fn set_perm_for_test(&mut self, perm: &str, on: bool, cx: &mut Context<Self>) {
        if perm == "network" {
            self.internet = on;
        } else if let Some(i) = PERMS.iter().position(|(p, _, _)| *p == perm) {
            self.perms[i] = on;
        } else if let Some(i) = EVENTS.iter().position(|(e, _)| *e == perm) {
            self.events[i] = on;
        }
        cx.notify();
    }

    pub(crate) fn input_for_test(&self, which: &str) -> Entity<InputState> {
        match which {
            "name" => &self.name,
            "id" => &self.id,
            "summary" => &self.summary,
            "new_group" => &self.new_group,
            "version" => &self.version,
            "author" => &self.author,
            _ => &self.network,
        }
        .clone()
    }

    pub(crate) fn preview_for_test(&self, cx: &App) -> String {
        newplugin::header_text(&self.value(cx), korean())
    }

    pub(crate) fn ai_request_for_test(&self, cx: &App) -> String {
        self.ai_request(cx)
    }
}

#[cfg(test)]
mod tests {
    /// 체크 상자 차례가 모듈의 권한·이벤트 표와 같다(표에 새 권한이 생기면 여기도 넣는다).
    #[test]
    fn checkbox_tables_follow_the_module_tables() {
        assert_eq!(super::PERMS.map(|p| p.0), md_studio_scripts::PERMISSIONS);
        assert_eq!(super::EVENTS.map(|e| e.0), md_studio_scripts::EVENTS);
    }
}
