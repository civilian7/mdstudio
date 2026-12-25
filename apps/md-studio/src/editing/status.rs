//! 상태 표시줄 문서 정보: 문서 이름과 `줄:열`.

use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::chrome;
use lumi_theme::layout::IconSize;

use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};

use crate::area::DocArea;

pub struct DocStatus {
    area: Entity<DocArea>,
    editor: Option<WeakEntity<EditorState>>,
    _area_sub: Subscription,
    _editor_sub: Option<Subscription>,
    /// 확대 슬라이더(상태 표시줄 오른쪽 끝).
    zoom: Entity<SliderState>,
    _zoom_sub: Subscription,
    /// 마지막에 센 캐럿 자리: (편집기, 글 판, 캐럿) → (줄, 열). 열은 줄 머리부터 글자를 세야 해서, 아주 긴 한 줄(축약 JSON·로그)
    /// 에서는 그릴 때마다 세면 입력이 끊긴다 — 글과 캐럿이 그대로면 다시 세지 않는다(2026-11-13 재검토).
    caret_cache: std::cell::Cell<Option<(EntityId, u64, usize, (usize, usize))>>,
}

/// 상태 표시줄 왼쪽 칸 화면.
pub(crate) fn view(area: Entity<DocArea>, cx: &mut App) -> AnyView {
    cx.new(|cx| {
        let sub = cx.observe(&area, |_, _, cx| cx.notify());
        // MCP 서버가 열리고 닫힐 때 칸을 다시 그린다
        cx.observe_global::<crate::ext::mcp_ui::McpStatusRev>(|_, cx| cx.notify()).detach();
        // 스크립트 상태 칸(`ui.status.set`)
        cx.observe_global::<crate::ext::scripts_host::ScriptStatus>(|_, cx| cx.notify()).detach();
        let (pct, (lo, hi)) = lumi_shell::zoom_state(cx);
        let zoom = cx.new(|_| SliderState::new().min(lo as f32).max(hi as f32).step(1.).default_value(pct as f32));
        let zoom_sub = cx.subscribe(&zoom, |_, _, ev: &SliderEvent, cx| {
            if let SliderEvent::Change(SliderValue::Single(v)) = ev {
                lumi_shell::set_zoom_percent(cx, v.round() as u32);
            }
        });
        DocStatus { area, editor: None, _area_sub: sub, _editor_sub: None, zoom, _zoom_sub: zoom_sub, caret_cache: Default::default() }
    })
    .into()
}

/// 캐럿 (줄, 열) — 1부터, 열은 글자 수.
fn caret(editor: &EditorState) -> (usize, usize) {
    let text = editor.text();
    let at = editor.cursor();
    let row = text.offset_to_point(at).row;
    let start = text.line_start_offset(row);
    let col = text.slice(start..at).to_string().chars().count();
    (row + 1, col + 1)
}

impl Render for DocStatus {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.area.read(cx).active_tab().map(|t| t.read(cx).editor().clone());
        let same = match (&editor, &self.editor) {
            (Some(e), Some(w)) => w.upgrade().is_some_and(|w| w == *e),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self._editor_sub = editor.as_ref().map(|e| cx.observe(e, |_, _, cx| cx.notify()));
            self.editor = editor.as_ref().map(Entity::downgrade);
        }
        let muted = cx.theme().muted_foreground;
        // 열린 문서가 없으면(홈 탭이 앞이거나 탭이 없음) 문서 칸(이름·제목 경로·읽기 전용·인코딩·줄 끝·줄:열·확대)은 숨기고
        // 문서와 무관한 칸(MCP·스크립트 상태)만 남긴다(2026-11-14 사용자 「열린 문서가 없을땐 하단 툴바는 감춰야」)
        let Some(editor) = editor else {
            let mut row = h_flex().flex_none().gap(lumi_theme::layout::gap_sm(cx)).items_center().h_full().text_color(muted);
            for (n, el) in app_cells(cx).into_iter().enumerate() {
                if n > 0 {
                    row = row.child(chrome::status_separator(cx));
                }
                row = row.child(el);
            }
            return h_flex().size_full().gap(lumi_theme::layout::gap_sm(cx)).items_center().child(div().flex_1()).child(row);
        };
        // 왼쪽: 지금 편집 중인 문서 이름(고친 문서는 ●), 나머지 정보는 모두 오른쪽
        let (name, dirty, enc, eol) = self
            .area
            .read(cx)
            .active_tab()
            .map(|t| {
                let t = t.read(cx);
                let d = t.document();
                // 인코딩: 변환해 들인 문서는 원래 인코딩 이름, UTF-8 은 BOM 여부 표시
                let enc = match d.converted_from() {
                    Some(n) => n.to_string(),
                    None if d.has_bom() => "UTF-8 BOM".to_string(),
                    None => "UTF-8".to_string(),
                };
                (t.title(), t.is_dirty(), enc, if d.used_crlf() { "CRLF" } else { "LF" })
            })
            .unwrap_or_default();
        let (line, col) = {
            let e = editor.read(cx);
            let key = (editor.entity_id(), e.text_revision(), e.cursor());
            match self.caret_cache.get() {
                Some((id, rev, at, pos)) if (id, rev, at) == key => pos,
                _ => {
                    let pos = caret(e);
                    self.caret_cache.set(Some((key.0, key.1, key.2, pos)));
                    pos
                }
            }
        };
        // 제목 경로(묶음 L, 보기 > 편집기 표시)
        let path = crate::status_extra::heading_path(&editor, line - 1, cx);
        // 왼쪽: `파일명 > 제목 > 제목`. 고친 문서는 파일명 **왼쪽**에 작은 점(2026-11-13 사용자: 이름 뒤의 큰 ● 대신 — 탭의 변경 점과 같은 크기)
        // 각 부분을 누르면 그 위치로 간다(파일명 = 문서 처음, 제목 = 그 제목 줄)
        let mut parts: Vec<(String, usize)> = vec![(name, 0)];
        parts.extend(path);
        let mut crumb = h_flex().min_w_0().overflow_hidden().whitespace_nowrap().items_center();
        if dirty {
            let dot = lumi_theme::layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 6.);
            crumb = crumb.child(
                div()
                    .debug_selector(|| "md-status-dirty".to_string())
                    .flex_none()
                    .size(px(dot))
                    .ml(lumi_theme::layout::gap_sm(cx))
                    .rounded_full()
                    .bg(cx.theme().primary),
            );
        }
        for (i, (text, target)) in parts.into_iter().enumerate() {
            if i > 0 {
                crumb = crumb.child(div().flex_none().px_1().text_color(muted).child(">"));
            }
            // 누를 수 있는 칸은 공용 칩(높이·여백·모서리가 다른 상태 표시줄 칩과 같다)
            crumb = crumb.child(
                chrome::chip(("md-crumb", i))
                    .label(text)
                    .debug_selector(format!("md-crumb-{i}"))
                    .build(cx)
                    .flex_none()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let Some(e) = this.editor.as_ref().and_then(|w| w.upgrade()) else { return };
                        e.update(cx, |s, cx| {
                            let off = s.text().line_start_offset(target.min(s.text().lines_len().saturating_sub(1)));
                            let pos = s.text().offset_to_position(off);
                            s.unfold_at(pos, cx);
                            s.set_cursor_position(pos, window, cx);
                            // 캐럿이 이미 그 자리여도(화면만 굴려 둔 경우) 문서명은 맨 위로 되돌린다
                            if target == 0 {
                                s.set_scroll_offset(point(px(0.), px(0.)), cx);
                            }
                            s.focus(window, cx);
                        });
                    })),
            );
        }
        // 구역 사이는 공용 상태 표시줄 구분선(높이의 50%, SQLStudio 와 같다)
        let sep = |cx: &App| chrome::status_separator(cx);
        let mut right: Vec<AnyElement> = Vec::new();
        // 열 블록 선택 모드(켜졌을 때만, 누르면 끈다 — manage/selection_cmds.rs)
        if crate::manage::selection_cmds::column_mode(cx) {
            // 글자 없이 아이콘 + 툴팁(다른 켜고 끄는 칸과 같다)
            right.push(
                chrome::chip("md-status-column")
                    .icon(Lucide::SquareDashedText)
                    .icon_color(cx.theme().primary)
                    .debug_selector("md-status-column")
                    .build(cx)
                    .flex_none()
                    .tooltip(t!("mdsel-status-column_tip"))
                    .on_click(|_, _, cx| {
                        let _ = lumi_shell::dispatch(cx, "editor.column_mode");
                    })
                    .into_any_element(),
            );
        }
        // 문서와 무관한 칸(MCP·스크립트 상태) — 문서가 없을 때도 남는다
        right.extend(app_cells(cx));
        // 실시간 미리보기 켜기/끄기(원본 상태 표시줄 「실시간 미리보기」 칸, 편집기만 보기에서만 누를 수 있다)
        // 편집기만 보기가 아니면 칸을 숨긴다(해당 없음)
        right.extend(crate::live_preview::status_chip(cx));
        // 읽기 전용 켜기/끄기(눌러서 바로 바꾼다)
        let ro = crate::menu_ctx::read_only(cx);
        right.push(
            chrome::chip("md-status-readonly")
                .icon(if ro { Lucide::Lock } else { Lucide::LockOpen })
                .when(ro, |c| c.icon_color(cx.theme().warning))
                .debug_selector("md-status-readonly")
                .build(cx)
                .flex_none()
                .tooltip(if ro { t!("status.readonly_on") } else { t!("status.readonly_off") })
                .on_click(|_, _, cx| {
                    let _ = lumi_shell::dispatch(cx, "view.read_only");
                })
                .into_any_element(),
        );
        // 시험이 보이는 인코딩을 확인한다(`md-status-encoding-<이름>` — 저장 뒤 UTF-8 로 바뀌는지)
        right.push(div().flex_none().debug_selector(|| format!("md-status-encoding-{enc}")).child(enc.clone()).into_any_element());
        right.push(div().flex_none().child(eol).into_any_element());
        // 줄:열은 고정 폭(자리 수가 바뀌어도 왼쪽 글이 흔들리지 않게): 줄 5자리·열 3자리까지 맞춘 폭(2026-11-12 사용자 「너비 조정」: 88 → 60, 넘치면 그만큼만 밀린다), 오른쪽 정렬
        right.push(div().flex_none().min_w(px(60.)).text_right().child(format!("{line}:{col}")).into_any_element());
        // 확대: (-)--o--(+) | 100% (Ctrl+- / Ctrl++ 와 같은 설정을 바꾼다)
        {
            let (pct, (lo, hi)) = lumi_shell::zoom_state(cx);
            if (self.zoom.read(cx).value().start() - pct as f32).abs() > 0.5 {
                self.zoom.update(cx, |s, cx| s.set_value(pct as f32, window, cx));
            }
            let _ = (lo, hi);
            let row = lumi_theme::layout::row_h(cx);
            // 확대 단추는 명령 단추: 툴팁의 단축키가 키맵(도구 > 단축키)을 따른다
            right.push(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .items_center()
                    .child(chrome::command_button("view.zoom_out").icon(Lucide::Minus).icon_size(IconSize::Small).id("md-status-zoom-out"))
                    .child(div().w(row * 1.6).debug_selector(|| "md-status-zoom-slider".to_string()).child(Slider::new(&self.zoom)))
                    .child(chrome::command_button("view.zoom_in").icon(Lucide::Plus).icon_size(IconSize::Small).id("md-status-zoom-in"))
                    .into_any_element(),
            );
            // 배율 글 = 「100%로 되돌리기」 명령 칩(자리 수가 바뀌어도 흔들리지 않게 최소 폭)
            right.push(
                div()
                    .flex_none()
                    .min_w(row * 1.7)
                    .flex()
                    .justify_end()
                    .child(chrome::command_button("view.zoom_reset").label(format!("{pct}%")).id("md-status-zoom-pct"))
                    .into_any_element(),
            );
        }
        let mut row = h_flex().flex_none().gap(lumi_theme::layout::gap_sm(cx)).items_center().h_full().text_color(muted);
        for (n, el) in right.into_iter().enumerate() {
            if n > 0 {
                row = row.child(sep(cx));
            }
            row = row.child(el);
        }
        h_flex()
            .size_full()
            .gap(lumi_theme::layout::gap_sm(cx))
            .items_center()
            .child(crumb)
            .child(div().flex_1())
            .child(sep(cx))
            .child(row)
    }
}

/// 문서와 무관한 상태 칸: 후원 링크, MCP 서버 켜짐/꺼짐(누르면 켜고 끈다), 스크립트가 건 상태 칸.
fn app_cells(cx: &mut Context<DocStatus>) -> Vec<AnyElement> {
    let mut right: Vec<AnyElement> = Vec::new();
    // 후원(GitHub Sponsors): 분홍 하트 + 「후원」(마우스를 올리면 글자도 분홍 — DiskCleaner 와 같은 모양).
    // 누르면 기본 브라우저로 후원 페이지를 연다(바깥 주소 관문 `safe_open`)
    {
        let pink: Hsla = rgb(0xdb61a2).into();
        let label = div().whitespace_nowrap().relative().top(-lumi_theme::layout::text_lift(cx)).group_hover("md-status-sponsor", move |s| s.text_color(pink)).child(t!("status.sponsor"));
        right.push(
            div()
                .group("md-status-sponsor")
                .flex_none()
                .child(
                    chrome::chip("md-status-sponsor")
                        .icon(Icon::empty().path(crate::app_icon::HEART_FILLED))
                        .icon_color(pink)
                        .child(label)
                        .debug_selector("md-status-sponsor")
                        .build(cx)
                        .accessibility_label(t!("status.sponsor"))
                        .cursor_pointer()
                        .tooltip(t!("status.sponsor_tip"))
                        .on_click(|_, _, cx| {
                            crate::safe_open::open_url(crate::ext::help::SPONSOR_URL, cx);
                        }),
                )
                .into_any_element(),
        );
    }
    // MCP 서버 켜짐/꺼짐 표시(누르면 켜고 끈다) — 꺼져 있어도 칸은 남는다
    {
        let on = crate::ext::mcp_ui::is_on(cx);
        let tip = match crate::ext::mcp_ui::listening_url(cx) {
            Some(_) => t!("status.mcp_tip_on"),
            None if on => t!("status.mcp_tip_starting"),
            None => t!("status.mcp_tip_off"),
        };
        right.push(
            // 글자 없이 아이콘만(2026-11-12 사용자): 켜짐은 색, 꺼짐은 보조색, 툴팁은 짧게(주소는 설정 > MCP 쪽에)
            chrome::chip("md-status-mcp")
                .icon(Lucide::Server)
                .icon_color(if on { cx.theme().success } else { cx.theme().muted_foreground })
                .debug_selector("md-status-mcp")
                .build(cx)
                .flex_none()
                .tooltip(tip)
                .on_click(|_, _, cx| {
                    let _ = lumi_shell::dispatch(cx, "tools.mcp_toggle");
                })
                .into_any_element(),
        );
    }
    // 스크립트가 건 상태 칸(스크립트마다 하나)
    right.extend(crate::ext::scripts_host::status_chips(cx));
    right
}
