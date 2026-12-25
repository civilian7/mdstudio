//! 「플러그인 정보」 창(2026-11-11, 사용자 결정): 스크립트 머리의 문서 주석(`@name`·`@group`·`@permissions` …)을 **양식으로** 고친다.
//! 플러그인 코드 탭 도구 줄의 [플러그인 정보] 단추(명령 `plugin.info`)가 연다.
//!
//! - 읽기·쓰기는 `md_studio_scripts::header::HeaderInfo` — 양식에 없는 꼬리표(`@id`·`@title`·`@calls` …)는 그대로 남는다.
//! - [확인]은 **편집기의 글**을 고친다(파일이 아니다 — 한 번의 편집이라 실행 취소로 되돌아가고, 저장은 평소대로 Ctrl+S).
//! - 입력값(`@param`)·비밀값(`@secret`)은 한 줄에 하나씩 주석에 적는 꼴 그대로 쓴다. 읽지 못하는 줄이 있으면 창 안에 알리고 닫지 않는다.
//! - 정보가 든 파일(파일 하나짜리는 그 파일, 폴더는 `main.js`)의 탭에서만 연다.

use gpui_kit::component::{
    Sizable as _, WindowExt as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState, Textarea, TextareaState},
    menu::{DropdownMenu as _, PopupMenuItem},
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use lumi_theme::layout;
use md_studio_scripts::{self as scripts, header::HeaderInfo};

use crate::tab::MdTab;

/// 권한 낱말과 그 이름(문구 키).
const PERMS: [(&str, &str); 7] = [
    ("text.read", "plughdr.p_text_read"),
    ("text.write", "plughdr.p_text_write"),
    ("document.read", "plughdr.p_doc_read"),
    ("document.write", "plughdr.p_doc_write"),
    ("app.read", "plughdr.p_app_read"),
    ("app.commands", "plughdr.p_app_commands"),
    ("ui.status", "plughdr.p_ui_status"),
];

pub(crate) struct HeaderForm {
    tab: WeakEntity<MdTab>,
    /// 처음 읽은 칸들(양식에 없는 꼬리표·모르는 권한 낱말을 남기려고).
    base: HeaderInfo,
    name: Entity<InputState>,
    /// 새 그룹 이름 칸(`picked` 가 `None` 일 때만 보인다 — 비우면 그룹 없음).
    group: Entity<InputState>,
    /// 드롭다운에 나오는 그룹(이미 있는 그룹 + 이 플러그인의 그룹).
    groups: Vec<String>,
    /// 고른 그룹. `None` = 「새 그룹...」(이름 칸에 적는다).
    picked: Option<String>,
    version: Entity<InputState>,
    author: Entity<InputState>,
    network: Entity<InputState>,
    agent: Entity<InputState>,
    description: Entity<TextareaState>,
    params: Entity<TextareaState>,
    secrets: Entity<TextareaState>,
    perms: [bool; 7],
    mcp: bool,
    on_saved: bool,
    error: Option<String>,
}

/// 그 권한이 켜져 있나: 낱말 그대로이거나 앞부분만(`document` = 읽기·쓰기 모두).
fn has_perm(list: &[String], perm: &str) -> bool {
    let base = perm.split('.').next().unwrap_or("");
    list.iter().any(|p| p == perm || (p == base && (perm.ends_with(".read") || perm.ends_with(".write"))))
}

/// 지금 탭이 정보가 든 파일인가(그 플러그인의 머리 주석 파일).
fn header_tab(tab: &Entity<MdTab>, cx: &App) -> bool {
    let t = tab.read(cx);
    let Some(path) = t.path() else { return false };
    crate::ext::plugin_bench::plugin_dir_of(path, cx).and_then(|d| scripts::header_file(&d)).is_some_and(|f| f == path)
}

/// 연다(코드 탭 도구 줄).
pub(crate) fn open(tab: Entity<MdTab>, window: &mut Window, cx: &mut App) {
    if !header_tab(&tab, cx) {
        window.push_notification(Notification::info(t!("plughdr.not_header")), cx);
        return;
    }
    let text = tab.read(cx).editor().read(cx).value().to_string();
    let info = HeaderInfo::read(&text);
    let weak = tab.downgrade();
    let form = cx.new(|cx| {
        let line = |v: &str, ph: String, window: &mut Window, cx: &mut Context<HeaderForm>| {
            let v = v.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(v))
        };
        let area = |v: String, ph: String, rows: (usize, usize), window: &mut Window, cx: &mut Context<HeaderForm>| cx.new(|cx| TextareaState::new(window, cx).auto_grow(rows.0, rows.1).placeholder(ph).default_value(v));
        // 권한을 적지 않았으면 기본(글 읽기·고치기)
        let list = info.permissions.clone().unwrap_or_else(|| vec!["text.read".into(), "text.write".into()]);
        let mut perms = [false; 7];
        for (i, (p, _)) in PERMS.iter().enumerate() {
            perms[i] = has_perm(&list, p);
        }
        // 그룹 드롭다운(새 플러그인 창과 같은 꼴): 내 플러그인 그룹 → 기본 플러그인 그룹(찾은 차례), 이 플러그인의 그룹이 없으면 맨 앞에
        let mut groups: Vec<String> = Vec::new();
        let entries = crate::ext::scripts_ui::discover_all(cx);
        for e in entries.iter().filter(|e| !e.builtin).chain(entries.iter().filter(|e| e.builtin)) {
            let g = crate::ext::plugin_manager::group_of(e, cx);
            if !g.is_empty() && !groups.contains(&g) {
                groups.push(g);
            }
        }
        let own = info.group.trim().to_string();
        if !own.is_empty() && !groups.contains(&own) {
            groups.insert(0, own.clone());
        }
        // 그룹이 없는 플러그인은 「새 그룹...」 + 빈 칸으로 연다(빈 칸 = 그룹 없음)
        let picked = (!own.is_empty()).then_some(own);
        HeaderForm {
            tab: weak,
            name: line(&info.name, String::new(), window, cx),
            group: line("", t!("plughdr.group_ph"), window, cx),
            groups,
            picked,
            version: line(&info.version, "1.0.0".into(), window, cx),
            author: line(&info.author, String::new(), window, cx),
            network: line(&info.network, t!("plughdr.network_ph"), window, cx),
            agent: line(&info.agent, t!("plughdr.agent_ph"), window, cx),
            description: area(info.description.clone(), t!("plughdr.description_ph"), (3, 8), window, cx),
            params: area(info.params.join("\n"), t!("plughdr.params_ph"), (2, 6), window, cx),
            secrets: area(info.secrets.join("\n"), t!("plughdr.secrets_ph"), (1, 4), window, cx),
            perms,
            mcp: info.mcp,
            on_saved: info.on_saved,
            base: info,
            error: None,
        }
    });
    let target = form.downgrade();
    let first = form.read(cx).name.read(cx).focus_handle(cx);
    let dialog = dialog_kit::form_dialog("HelpScripts", || t!("plughdr.title").into())
        .width(DialogWidth::L)
        .enter_submits(false)
        .initial_focus(first)
        .on_submit(move |window, cx| target.update(cx, |f, cx| f.submit(window, cx)).unwrap_or(true));
    let submit = dialog.submitter();
    dialog.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(form.clone())
                .child(dialog_kit::button_row(cx).ok(submit.button("plughdr-ok", t!("common.ok"))).cancel(dialog_kit::cancel_button("plughdr-cancel"))),
        )
    });
}

impl HeaderForm {
    /// 양식의 칸들.
    fn info(&self, cx: &App) -> HeaderInfo {
        let one = |e: &Entity<InputState>| e.read(cx).value().trim().to_string();
        let lines = |e: &Entity<TextareaState>| e.read(cx).value().lines().map(|l| l.trim().trim_start_matches("@param").trim_start_matches("@secret").trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>();
        // 켠 권한 + 양식에 없는 권한 낱말(그대로 남긴다)
        let mut perms: Vec<String> = PERMS.iter().zip(self.perms).filter(|(_, on)| *on).map(|((p, _), _)| p.to_string()).collect();
        for p in self.base.permissions.iter().flatten() {
            let known = PERMS.iter().any(|(k, _)| k == p || k.split('.').next() == Some(p.as_str()));
            if !known && !perms.contains(p) {
                perms.push(p.clone());
            }
        }
        HeaderInfo {
            name: one(&self.name),
            group: self.picked.clone().unwrap_or_else(|| one(&self.group)),
            version: one(&self.version),
            author: one(&self.author),
            description: self.description.read(cx).value().trim().to_string(),
            permissions: Some(perms),
            network: one(&self.network),
            mcp: self.mcp,
            agent: one(&self.agent),
            on_saved: self.on_saved,
            params: lines(&self.params),
            secrets: lines(&self.secrets),
            rest: self.base.rest.clone(),
            // 언어별 설명(`@description:en`)은 양식에 없다 — 그대로 남긴다
            local_descriptions: self.base.local_descriptions.clone(),
        }
    }

    /// [확인]: 머리 주석을 새로 써서 편집기에 넣는다(한 번의 편집). 읽지 못하면 까닭을 보이고 닫지 않는다.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tab.upgrade() else { return true };
        let info = self.info(cx);
        if info.name.is_empty() {
            self.error = Some(t!("plugmgr.name_empty"));
            cx.notify();
            return false;
        }
        let editor = tab.read(cx).editor().clone();
        let now = editor.read(cx).value().to_string();
        let next = info.write(&now);
        let path = tab.read(cx).path().map(|p| p.to_path_buf()).unwrap_or_default();
        if let Err(e) = scripts::Manifest::from_script(&path, &next) {
            self.error = Some(t!("plughdr.invalid", error = e));
            cx.notify();
            return false;
        }
        if let Some((range, text)) = md_studio_ai::textpos::minimal_edit(&now, &next) {
            editor.update(cx, |e, cx| e.apply_edits(vec![(range, text)], window, cx));
        }
        true
    }

    /// 그룹 고르기(드롭다운): `None` = 「새 그룹...」 — 이름 칸으로 초점을 옮긴다.
    fn pick_group(&mut self, g: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if g.is_none() {
            self.group.update(cx, |s, cx| s.focus(window, cx));
        }
        self.picked = g;
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn pick_group_for_test(&mut self, g: Option<String>, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_group(g, window, cx);
        self.group.update(cx, |s, cx| s.set_value(name.to_string(), window, cx));
    }

    #[cfg(test)]
    pub(crate) fn groups_for_test(&self) -> (Vec<String>, Option<String>) {
        (self.groups.clone(), self.picked.clone())
    }

    #[cfg(test)]
    pub(crate) fn set_for_test(&mut self, name: &str, network: &str, perm: &str, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |s, cx| s.set_value(name.to_string(), window, cx));
        self.network.update(cx, |s, cx| s.set_value(network.to_string(), window, cx));
        if let Some(i) = PERMS.iter().position(|(p, _)| *p == perm) {
            self.perms[i] = on;
        }
    }

    #[cfg(test)]
    pub(crate) fn submit_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.submit(window, cx)
    }
}

/// 시험용: 창을 띄우지 않고 양식만 만든다.
#[cfg(test)]
pub(crate) fn form_for_test(tab: &Entity<MdTab>, window: &mut Window, cx: &mut App) -> Option<Entity<HeaderForm>> {
    open(tab.clone(), window, cx);
    cx.try_global::<Probe>().and_then(|p| p.0.upgrade())
}

#[cfg(test)]
struct Probe(WeakEntity<HeaderForm>);
#[cfg(test)]
impl Global for Probe {}

impl Render for HeaderForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            let me = cx.weak_entity();
            cx.defer(move |cx| cx.set_global(Probe(me)));
        }
        let gap = dialog_kit::row_gap(cx);
        let w = LabelWidth::Short;
        let half = |a: AnyElement, b: AnyElement| h_flex().gap(dialog_kit::group_gap(cx)).items_start().child(div().flex_1().min_w_0().child(a)).child(div().flex_1().min_w_0().child(b));
        let perms = h_flex().flex_wrap().gap_x_4().gap_y_1().children(PERMS.iter().enumerate().map(|(i, (_, key))| {
            Checkbox::new(("plughdr-perm", i)).small().label(t!(*key)).checked(self.perms[i]).on_click(cx.listener(move |v, on: &bool, _, cx| {
                v.perms[i] = *on;
                cx.notify();
            }))
        }));
        let checks = v_flex()
            .gap_1()
            .child(Checkbox::new("plughdr-mcp").small().label(t!("plughdr.mcp")).checked(self.mcp).on_click(cx.listener(|v, on: &bool, _, cx| {
                v.mcp = *on;
                cx.notify();
            })))
            .child(Checkbox::new("plughdr-saved").small().label(t!("plughdr.on_saved")).checked(self.on_saved).on_click(cx.listener(|v, on: &bool, _, cx| {
                v.on_saved = *on;
                cx.notify();
            })));
        // 그룹: 드롭다운(있는 그룹 + 새 그룹...) — 새 그룹이면 옆에 이름 칸(새 플러그인 창과 같다)
        let group_label = self.picked.clone().unwrap_or_else(|| t!("plugnew.group_new"));
        let (groups, current, me) = (self.groups.clone(), self.picked.clone(), cx.weak_entity());
        let group_pick = Button::new("plughdr-group").small().outline().w_full().label(group_label).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
            for g in groups.clone() {
                let m = me.clone();
                let checked = current.as_deref() == Some(g.as_str());
                menu = menu.item(PopupMenuItem::new(g.clone()).checked(checked).on_click(move |_, window, cx| {
                    let g = g.clone();
                    let _ = m.update(cx, |v, cx| v.pick_group(Some(g), window, cx));
                }));
            }
            let m = me.clone();
            let menu = if groups.is_empty() { menu } else { menu.separator() };
            menu.item(PopupMenuItem::new(t!("plugnew.group_new")).checked(current.is_none()).on_click(move |_, window, cx| {
                let _ = m.update(cx, |v, cx| v.pick_group(None, window, cx));
            }))
        });
        let group_row = h_flex()
            .w_full()
            .gap(layout::gap_md(cx))
            .child(div().flex_1().min_w_0().child(group_pick))
            .when(self.picked.is_none(), |r| r.child(div().flex_1().min_w_0().child(Input::new(&self.group).small())));
        v_flex()
            .id("plughdr")
            .debug_selector(|| "plughdr".into())
            .gap(gap)
            .child(dialog_kit::field_row(t!("plughdr.name"), w, Input::new(&self.name).small(), cx))
            .child(dialog_kit::field_row(t!("plughdr.group"), w, group_row, cx))
            .child(half(
                dialog_kit::field_row(t!("plughdr.version"), w, Input::new(&self.version).small(), cx).into_any_element(),
                dialog_kit::field_row(t!("plughdr.author"), w, Input::new(&self.author).small(), cx).into_any_element(),
            ))
            .child(dialog_kit::field_row_top(t!("plughdr.description"), w, Textarea::new(&self.description), cx))
            .child(dialog_kit::section(t!("plughdr.sec_access"), cx))
            .child(dialog_kit::field_row_top(t!("plughdr.permissions"), w, perms, cx))
            .child(dialog_kit::field_row(t!("plughdr.network"), w, Input::new(&self.network).small(), cx))
            .child(dialog_kit::field_row_top(t!("plughdr.secrets"), w, Textarea::new(&self.secrets), cx))
            .child(dialog_kit::section(t!("plughdr.sec_run"), cx))
            .child(dialog_kit::field_row_top(t!("plughdr.params"), w, Textarea::new(&self.params), cx))
            .child(dialog_kit::field_row_top("", w, checks, cx))
            .child(dialog_kit::field_row(t!("plughdr.agent"), w, Input::new(&self.agent).small(), cx))
            .when_some(self.error.clone(), |d, e| d.child(dialog_kit::error_text(e, cx)))
    }
}
