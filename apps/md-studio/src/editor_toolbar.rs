//! 편집기 도구 모음: 편집기(탭 본문) 바로 위 한 줄. 높이는 옆 사이드바(탐색기) 도구 줄과 같은 `Bar::Side`(32)로 맞춘다. 위쪽 주 도구 모음은 앱 공통 기능(파일·편집·보기·문서)을,
//! 이 줄은 편집기 기능을 단추로 둔다.
//!
//! - 맨 앞 묶음 = 보기 형태(편집기만 | 편집기+미리보기 | 미리보기만, F9 는 차례로 넘긴다). 늘 보인다(2026-11-07: 주 도구 모음·탭 줄에서는 뺐지만 여기는 유지).
//! - 그 뒤 = 보이는 편집기 밴드(찾기·서식·제목·목록·삽입·표·도구·북마크, `bands.rs` 의 `editor` 밴드).
//!   밴드를 켜고 끄는 것은 보기 > 도구 모음 ▸ 그대로(`toolbar_custom::group_shown`).
//! - **사용자 지정(2026-11-07)**: 편집 명령의 집은 이 줄이다(활동 바는 패널 전환 + 앱 수준 빠른 동작). 줄 오른쪽 누르기 = 사용자 지정 창
//!   (`editor_toolbar_window` — 2026-11-15: 항목 하나짜리 메뉴 대신 바로 연다), 명령
//!   `editor_toolbar.customize` = 설정 「도구 모음·단추」 쪽(편집기 도구 모음 탭). 밴드 단추 하나하나 숨기기·메뉴 명령 올리기·묶음 안 순서를 설정 `[editor_toolbar]`에
//!   기본과의 차이만 저장한다(`Target::EditorToolbar`). 보기 형태 묶음은 고정(사용자 지정 대상 아님).

use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_shell::chrome::{self, Bar, command_button};

use lumi_shell::toolbar_custom::Slot;
use lumi_theme::TextRoleExt as _;

/// 맨 앞 묶음의 명령.
pub(crate) const VIEW_GROUP: &[&str] = &["view.mode_editor", "view.mode_split", "view.mode_preview"];


/// 미리보기만 보기에서 쓸 수 있는 기능 묶음(미리보기 문맥 메뉴와 같은 명령): 복사·모두 선택 | 찾기 | 인쇄·내보내기.
pub(crate) const PREVIEW_GROUPS: &[&[&str]] = &[
    &["edit.copy", "edit.select_all"],
    &["file.export"],
];

/// 마크다운이 아닌 탭(일반 텍스트·소스코드 — `doc_kind.rs`)의 공통 편집 도구 모음(2026-11-11 사용자 결정): 어떤 글에나 통하는
/// 편집 명령만 둔다. 저장 | 실행 취소·다시 실행 | 잘라내기·복사·붙여넣기 | 찾기·바꾸기·줄로·파일에서 찾기 | 줄 편집 | 북마크 | 보기.
pub(crate) const PLAIN_GROUPS: &[&[(&str, gpui_kit::assets::IconName)]] = {
    use gpui_kit::assets::IconName as I;
    &[
        &[("file.save", I::Save)],
        &[("edit.undo", I::Undo2), ("edit.redo", I::Redo2)],
        &[("edit.cut", I::Scissors), ("edit.copy", I::Copy), ("edit.paste", I::ClipboardPaste)],
        &[("edit.find", I::Search), ("edit.replace", I::Replace), ("go.line", I::ArrowRightToLine), ("edit.find_in_files", I::FileSearch)],
        &[
            ("editor.outdent", I::ListIndentDecrease),
            ("editor.indent", I::ListIndentIncrease),
            ("editor.line_move_up", I::ArrowUp),
            ("editor.line_move_down", I::ArrowDown),
            ("editor.line_duplicate", I::CopyPlus),
        ],
        &[("go.bookmark_toggle", I::Bookmark), ("go.bookmark_prev", I::ChevronUp), ("go.bookmark_next", I::ChevronDown)],
        &[("view.word_wrap", I::TextWrap), ("view.line_numbers", I::ListOrdered)],
    ]
};

/// 공통 도구 모음의 명령 가운데 아이콘이 없는 것에 아이콘을 붙인다(모든 명령 등록이 끝난 뒤 — 이미 있는 아이콘은 그대로).
pub(crate) fn register_plain_icons(reg: &mut lumi_shell::ActionRegistry) -> Result<(), lumi_shell::RegistryError> {
    for (id, icon) in PLAIN_GROUPS.iter().flat_map(|g| g.iter()) {
        if reg.get(id).is_some_and(|s| s.icon_name().is_none()) {
            reg.set_icon(id, icon.clone())?;
        }
    }
    Ok(())
}

/// 도구 모음의 갈래.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarKind {
    /// 마크다운 편집기: 보기 형태 묶음 + 밴드 단추.
    Edit,
    /// 미리보기만: 보기 형태 묶음 + 미리보기에서 쓸 수 있는 묶음.
    Preview,
    /// 텍스트·소스코드 탭: 공통 편집 묶음([`PLAIN_GROUPS`]).
    Plain,
}

/// 줄 안 칸 하나(너비가 모자라면 뒤에서부터 넘침 메뉴로 간다).
enum Item {
    Sep,
    Action(SharedString),
    /// 명령이 아닌 칸(찾기 칸) — 넘치면 감춘다(넘침 메뉴에는 없다).
    Widget(AnyElement),
}

/// 넘침 계산 상태(그리기를 지나 이어진다 — 주 도구 모음과 같은 방식: 칸 위치를 재서 줄 오른쪽 끝을 넘는 첫 칸을 기억).
#[derive(Clone, Default)]
struct Measure {
    bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    fit: std::rc::Rc<std::cell::Cell<Option<usize>>>,
}

thread_local! {
    static MEASURE: Measure = Measure::default();
}

/// 편집기 도구 모음 줄.
/// `full` 이 거짓(미리보기만)이면 보기 형태 묶음 뒤에 미리보기에서 쓸 수 있는 기능 묶음([PREVIEW_GROUPS])만 둔다(편집 단추는 편집기가 없으니 뺀다).
/// 너비가 모자라면 오른쪽 끝 칸부터 감추고 `»` 넘침 메뉴로 보낸다(보기 형태 묶음은 늘 보인다).
pub(crate) fn render(cx: &App, kind: BarKind, preview: Option<&Entity<crate::preview::Preview>>) -> Option<Div> {
    let gap = lumi_theme::layout::gap_xs(cx);
    // 넘칠 수 있는 칸들(보기 형태 묶음 뒤)
    let mut items: Vec<Item> = Vec::new();
    if kind == BarKind::Plain {
        for (n, group) in PLAIN_GROUPS.iter().enumerate() {
            // 맨 앞 묶음 앞에는 구분선을 두지 않는다(보기 형태 묶음이 없다)
            if n > 0 {
                items.push(Item::Sep);
            }
            items.extend(group.iter().map(|(id, _)| Item::Action((*id).into())));
        }
    } else if kind == BarKind::Preview {
        for (n, ids) in PREVIEW_GROUPS.iter().enumerate() {
            items.push(Item::Sep);
            items.extend(ids.iter().map(|id| Item::Action((*id).into())));
            // 복사 묶음 바로 뒤에 찾기 칸을 고정한다
            if n == 0 && let Some(p) = preview {
                items.push(Item::Sep);
                items.push(Item::Widget(find_field(p, gap, cx)));
            }
        }
    } else {
        // 밴드 단추(설정 `[editor_toolbar]`의 숨김·추가·순서 + 묶음 보임)를 묶음째
        let mut group: Vec<SharedString> = Vec::new();
        let flush = |items: &mut Vec<Item>, group: &mut Vec<SharedString>| {
            if group.is_empty() {
                return;
            }
            items.push(Item::Sep);
            items.extend(std::mem::take(group).into_iter().map(Item::Action));
        };
        for slot in lumi_shell::toolbar_custom::editor_toolbar_slots(cx) {
            match slot {
                Slot::Action(id) => group.push(id),
                _ => flush(&mut items, &mut group),
            }
        }
        flush(&mut items, &mut group);
    }
    let count = items.len();
    let measure = MEASURE.with(Clone::clone);
    let fit = measure.fit.get().filter(|n| *n < count);
    let overflow: Vec<SharedString> = fit
        .map(|n| items[n..].iter().filter_map(|it| if let Item::Action(id) = it { Some(id.clone()) } else { None }).collect())
        .unwrap_or_default();
    // 넘친 칸도 자리는 그대로 두고(보이지 않게) 다음 그리기에서 넘침 위치를 다시 잰다.
    let mut inner = h_flex()
        .debug_selector(|| "md-etb-inner".into())
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(gap)
        .items_center()
        .overflow_x_hidden()
        .relative()
        .child({
            let b = measure.bounds.clone();
            canvas(move |bounds, _, _| b.set(bounds), |_, _, _, _| {}).absolute().size_full()
        })
        .on_children_prepainted({
            let (bounds, fit_cell) = (measure.bounds.clone(), measure.fit.clone());
            move |children, window, cx| {
                let limit = bounds.get().right().round();
                let first_out = children.iter().skip(1).position(|b| b.size.width > Pixels::ZERO && b.right().round() > limit);
                if fit_cell.get() != first_out {
                    fit_cell.set(first_out);
                    // 그리는 도중에는 `refresh` 가 무시된다 → 그리기가 끝난 뒤
                    window.defer(cx, |window, _| window.refresh());
                }
            }
        });
    for (ix, item) in items.into_iter().enumerate() {
        let shown = fit.is_none_or(|n| ix < n);
        // 넘침 바로 앞 구분선도 감춘다(끝에 구분선만 남지 않게)
        let sep_shown = fit.is_none_or(|n| ix + 1 < n);
        inner = inner.child(match item {
            Item::Sep => chrome::toolbar_separator(Bar::Side, cx).when(!sep_shown, |d| d.invisible()).into_any_element(),
            Item::Action(id) => div().flex_none().when(!shown, |d| d.invisible()).child(command_button(id.clone()).id(format!("md-etb-{id}"))).into_any_element(),
            Item::Widget(el) => div().flex_none().when(!shown, |d| d.invisible()).child(el).into_any_element(),
        });
    }
    let mut bar = chrome::panel_toolbar(Bar::Side, cx)
        .debug_selector(|| "md-etb".into())
        // 보기 형태 묶음은 마크다운 문서에만(텍스트·코드 탭에는 미리보기가 없다)
        .when(kind != BarKind::Plain, |bar| bar.child(h_flex().flex_none().gap(gap).children(VIEW_GROUP.iter().map(|id| command_button(*id).id(format!("md-etb-{id}"))))))
        .child(inner);
    if !overflow.is_empty() {
        bar = bar.child(overflow_button(overflow, cx));
    }
    // 오른쪽 누르기(빈 곳·단추 위) = 사용자 지정 창을 바로 연다(2026-11-15 사용자: 항목이 「사용자 지정...」 하나뿐인 메뉴는 띄우지
    // 않는다 — 항목 하나짜리 메뉴 금지. 2026-11-13 에 버튼 체크·더 추가 ▸·기본값으로를 빼고 그 일을 모두 별도 창
    // `editor_toolbar_window` 로 옮긴 뒤 남은 한 항목이었다). 사용자 지정은 마크다운 편집 도구 모음의 것이다(공통 도구 모음은
    // 고정 구성이라 오른쪽 누르기에 아무 일도 없다)
    Some(div().w_full().flex_none().child(bar.when(kind != BarKind::Plain, |bar| {
        bar.on_mouse_down(MouseButton::Right, |_, _, cx| {
            cx.stop_propagation();
            crate::editor_toolbar_window::open(cx);
        })
    })))
}

/// 넘친 명령을 모은 `»` 단추(누르면 메뉴).
fn overflow_button(ids: Vec<SharedString>, cx: &App) -> AnyElement {
    use gpui_kit::component::menu::DropdownMenu as _;
    div()
        .flex_none()
        .debug_selector(|| "md-etb-overflow".to_string())
        .child(
            // 다른 도구 줄 아이콘 단추와 같은 칩(20 정사각, 아이콘 14)
            chrome::icon_chip("md-etb-overflow", gpui_kit::assets::IconName::ChevronsRight, lumi_theme::layout::IconSize::Medium, cx)
                .tooltip(lumi_i18n::t!("shell.toolbar.overflow"))
                .dropdown_menu(move |menu, _, cx| lumi_shell::toolbar_custom::menu::fill_overflow(menu, &ids, cx)),
        )
        .into_any_element()
}

/// 미리보기만 보기 도구 모음의 찾기 칸: [찾는 말][n/m][이전][다음]. 말이 바뀌는 대로 미리보기가 강조하고 Enter 는 다음, Esc 는 지운다.
fn find_field(preview: &Entity<crate::preview::Preview>, gap: Pixels, cx: &App) -> AnyElement {
    use gpui_kit::assets::IconName as Lucide;
    use lumi_theme::layout::IconSize;
    let row = lumi_theme::layout::row_h(cx);
    let muted = gpui_kit::component::ActiveTheme::theme(cx).muted_foreground;
    let (prev, next) = (preview.clone(), preview.clone());
    let mut el = h_flex().flex_none().items_center().gap(gap).debug_selector(|| "md-pfind".to_string());
    if let Some((input, status)) = preview.read(cx).find_ui() {
        el = el
            .child(div().w(row * 11.).debug_selector(|| "md-pfind-input".to_string()).child(lumi_shell::SearchInput::new("md-pfind-field", &input)))
            .child(div().flex_none().min_w(row * 2.).text_small().text_color(muted).child(status));
    }
    el.child(
        chrome::icon_button("md-pfind-prev", Lucide::ChevronUp, IconSize::Medium, cx)
            .debug_selector(|| "md-pfind-prev".to_string())
            .tooltip(lumi_i18n::t!("pfind-prev"))
            .on_click(move |_, _, cx| prev.update(cx, |p, cx| p.find_next(false, cx))),
    )
    .child(
        chrome::icon_button("md-pfind-next", Lucide::ChevronDown, IconSize::Medium, cx)
            .debug_selector(|| "md-pfind-next".to_string())
            .tooltip(lumi_i18n::t!("pfind-next"))
            .on_click(move |_, _, cx| next.update(cx, |p, cx| p.find_next(true, cx))),
    )
    .into_any_element()
}