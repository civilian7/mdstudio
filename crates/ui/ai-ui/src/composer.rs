//! 작성부 틀: 컨텍스트 칩 줄 / 입력란(자동 1~6줄, 손잡이로 수동 높이) / 도구 줄 + 높이 손잡이·슬래시 목록 자리(docs/77 8절).
//!
//! 두 앱(SQLStudio·MDStudio) 패널이 똑같이 두 벌 갖던 **치수 재기·자람 범위·높이 손잡이·입력란 상자**를 한 곳에 둔다.
//! 칩 줄·도구 줄·보내기 묶음의 내용(작업 단추, 보낼 내용 메뉴 …)과 입력 사건(위/아래·Enter·Esc)의 처리는 앱이 넘긴다.
//! 계산(줄 수·한도·파일 형식)은 `lumi_shell::ai_chat::composer`가 쥔다.
//!
//! 보안: 이 틀에는 보내는 길이 없다(보내기 단추·Enter 처리는 앱이 넘긴 요소·클로저). 자료는 지시가 아니다 규칙은 요청 쪽(엔진)이 강제한다.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{InteractiveElementExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_shell::ai_chat::{self as kit, ToolbarLook, composer};
use lumi_theme::layout;

/// 작성부 높이 손잡이 끌기 운반 값.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DragComposer;

/// 작성부 상태(높이·재기 값). 패널이 한 개 쥐고, 틀 함수와 사건 처리가 같이 쓴다.
pub struct ComposerState {
    /// 작성부 폭(도구 줄 모양 결정, 그리기 때 잰다).
    pub width: Rc<Cell<Pixels>>,
    /// 마지막으로 잰 치수.
    pub geo: Rc<Cell<composer::Geometry>>,
    /// 지금 패널에서 허용되는 입력란 최대 줄 수.
    pub max: Rc<Cell<usize>>,
    /// 수동 높이(줄 수, `None` = 자동).
    pub rows: Option<usize>,
    /// 입력 상태에 마지막으로 건 자람 범위.
    pub grow_applied: (usize, usize),
    /// 높이 손잡이의 키보드 초점.
    pub resize_focus: FocusHandle,
    /// 시험용으로 폭을 고정한다(`None`이면 잰 폭).
    pub forced_width: Option<Pixels>,
    store: Option<PathBuf>,
}

impl ComposerState {
    /// `store` = 높이를 남기는 파일(없으면 남기지 않음). 남긴 줄 수가 있으면 불러온다.
    pub fn new(store: Option<PathBuf>, cx: &mut App) -> Self {
        let rows = store.as_deref().and_then(composer::load_from);
        Self {
            width: Rc::new(Cell::new(Pixels::ZERO)),
            geo: Default::default(),
            max: Rc::new(Cell::new(composer::UNKNOWN_MAX)),
            rows,
            grow_applied: (composer::AUTO_MIN_ROWS, composer::AUTO_MAX_ROWS),
            resize_focus: cx.focus_handle().tab_stop(true),
            forced_width: None,
            store,
        }
    }

    /// 지금 도구 줄 모양.
    pub fn toolbar_look(&self, cx: &App) -> ToolbarLook {
        let width = self.forced_width.unwrap_or_else(|| self.width.get());
        kit::toolbar_look(f32::from(width), lumi_theme::ui_font_size(cx).as_f32())
    }

    /// 입력란 수동 높이를 정한다(`None` = 자동). `save`면 파일에 남긴다(끄는 중에는 놓을 때만).
    pub fn set_rows<P: 'static>(&mut self, rows: Option<usize>, save: bool, cx: &mut Context<P>) {
        if self.rows != rows {
            self.rows = rows;
            cx.notify();
        }
        if save
            && let Some(path) = &self.store
            && let Err(e) = composer::save_to(path, rows)
        {
            log::warn!("AI 입력란 높이 저장 실패: {e}");
        }
    }

    /// 입력 상태의 자람 범위를 지금 수동 높이·패널 한도에 맞춘다(바뀔 때만 건다).
    pub fn apply_grow<P: 'static>(&mut self, input: &Entity<TextareaState>, cx: &mut Context<P>) {
        let range = composer::grow_range(self.rows, self.max.get());
        if range != self.grow_applied {
            self.grow_applied = range;
            input.update(cx, |s, cx| s.set_auto_grow(range.0, range.1, cx));
        }
    }

    /// 높이 손잡이 키: ↑ 한 줄 크게, ↓ 한 줄 작게, Home 자동(저장). 처리했으면 `true`.
    pub fn on_resize_key<P: 'static>(&mut self, ev: &KeyDownEvent, cx: &mut Context<P>) -> bool {
        let m = &ev.keystroke.modifiers;
        if m.control || m.alt || m.shift || m.platform {
            return false;
        }
        let Some(step) = composer::step_for_key(ev.keystroke.key.as_str()) else { return false };
        let shown = self.geo.get().shown_rows();
        let rows = composer::step(self.rows, shown, self.max.get(), step);
        self.set_rows(rows, true, cx);
        true
    }

    /// 끄는 동안 마우스 y 에 맞춰 줄 수를 바꾼다(저장 안 함).
    pub fn drag_to<P: 'static>(&mut self, y: f32, cx: &mut Context<P>) {
        let rows = self.geo.get().rows_at(y, self.max.get());
        self.set_rows(Some(rows), false, cx);
    }

    /// 놓은 자리의 줄 수를 정하고 저장한다.
    pub fn drop_at<P: 'static>(&mut self, y: f32, cx: &mut Context<P>) {
        let rows = self.geo.get().rows_at(y, self.max.get());
        self.set_rows(Some(rows), true, cx);
    }

    /// 패널 높이를 적는다(패널 맨 위에 [`crate::chat::panel_height_probe`]를 둘 때 쓴다).
    pub fn panel_height_sink(&self) -> impl Fn(f32) + 'static {
        let geo = self.geo.clone();
        move |h| {
            let mut g = geo.get();
            g.panel_h = h;
            geo.set(g);
        }
    }
}

/// 패널 바닥(전체)이 손잡이 끌기·놓기를 받게 한다(끌면 손잡이 밖으로 마우스가 나가도 따라온다).
pub fn wire_drag<P: 'static, E: InteractiveElement>(el: E, state: fn(&mut P) -> &mut ComposerState, cx: &mut Context<P>) -> E {
    el.on_drag_move(cx.listener(move |this: &mut P, e: &DragMoveEvent<DragComposer>, _, cx| {
        state(this).drag_to(e.event.position.y.as_f32(), cx);
    }))
    .on_drop(cx.listener(move |this: &mut P, _: &DragComposer, window, cx| {
        state(this).drop_at(window.mouse_position().y.as_f32(), cx);
    }))
}

/// 틀 그리기 값: 시험용 ID·키 문맥·문구(앱이 정한다).
pub struct FrameSpec {
    /// 작성부 전체·도구 줄·입력란·높이 손잡이의 `debug_selector` ID.
    pub composer_id: &'static str,
    pub toolbar_id: &'static str,
    pub input_id: &'static str,
    pub resize_id: &'static str,
    /// 입력란 키 문맥(앱이 위/아래·Enter·Esc 액션을 건다).
    pub input_context: &'static str,
    /// 입력란 접근성 이름.
    pub input_label: String,
    /// 높이 손잡이 접근성 이름·설명(툴팁에도 쓴다).
    pub resize_label: String,
    pub resize_tip: String,
}

/// 작성부 틀. `chips` = 컨텍스트 칩 줄, `tools` = 도구 줄 왼쪽(작업 단추들, 남는 폭을 차지), `send` = 도구 줄 오른쪽 묶음
/// (옵션·보내기), `slash` = 입력란 위에 뜨는 슬래시 목록(없으면 `None`), `wire_input` = 입력란 상자에 앱의 액션을 거는 클로저(상자와 `cx`를 받는다).
#[allow(clippy::too_many_arguments)]
pub fn frame<P: 'static>(
    spec: FrameSpec,
    state_of: fn(&mut P) -> &mut ComposerState,
    state: &ComposerState,
    input: &Entity<TextareaState>,
    chips: impl IntoElement,
    tools: impl IntoElement,
    send: impl IntoElement,
    slash: Option<AnyElement>,
    wire_input: impl FnOnce(Div, &mut Context<P>) -> Div,
    window: &mut Window,
    cx: &mut Context<P>,
) -> Div {
    let gap = layout::gap_sm(cx);
    // 폭·높이 재기: 모양이 바뀌는 폭이나 최대 줄 수가 바뀌면 다시 그린다.
    let width = state.width.clone();
    let weak = cx.entity().downgrade();
    let ui = lumi_theme::ui_font_size(cx).as_f32();
    let geo = state.geo.clone();
    let max_cell = state.max.clone();
    let header_h = f32::from(layout::bar_h(cx));
    let measure = canvas(
        move |b, _, cx| {
            let old = width.replace(b.size.width);
            let mut g = geo.get();
            g.composer_top = b.top().as_f32();
            g.composer_h = b.size.height.as_f32();
            geo.set(g);
            let max = g.max_rows(header_h);
            let max_changed = max_cell.replace(max) != max;
            if max_changed || kit::toolbar_look(f32::from(old), ui) != kit::toolbar_look(f32::from(b.size.width), ui) {
                let _ = weak.update(cx, |_, cx| cx.notify());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    // 입력란 + 그 치수 재기(위·아래 경계, 줄 높이, 비었을 때 여백 다시 재기: 보이는 줄 = 건 최소 줄)
    let geo = state.geo.clone();
    // 입력 상태가 지난 배치에서 잰 줄 높이를 읽기만 한다(행간을 정하지 않는다).
    let line_h = TextareaState::line_height(input.read(cx)).map(|l| l.as_f32()).unwrap_or(0.);
    let calibrate = input.read(cx).value().is_empty().then_some(state.grow_applied.0);
    let input_id = spec.input_id;
    let input_box = wire_input(div().relative().w_full().debug_selector(move || input_id.into()).key_context(spec.input_context), cx)
        .child(Textarea::new(input).rounded_none().aria_label(spec.input_label))
        .child(
            canvas(
                move |b, _, _| {
                    let mut g = geo.get();
                    g.input_top = b.top().as_f32();
                    g.input_bottom = b.bottom().as_f32();
                    if line_h > 0. {
                        g.line_h = line_h;
                        if let Some(rows) = calibrate {
                            g.pad = (b.size.height.as_f32() - line_h * rows as f32).max(0.);
                        }
                    }
                    geo.set(g);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    // 높이 손잡이: 작성부 위 경계에 걸친다(레퍼런스 스플리터와 같은 모양). 끌기·놓기는 패널 전체가 받는다([`wire_drag`]).
    let focused = state.resize_focus.is_focused(window);
    let rows_now = state.rows;
    let tip = spec.resize_tip.clone();
    let resize_id = spec.resize_id;
    let handle = gpui_kit::component::resize_handle::<DragComposer, kit::SplitGhost>(resize_id, Axis::Vertical)
        .with_appearance(kit::split_line_appearance(focused))
        .on_drag(DragComposer, |_, _, _, cx| cx.new(|_| kit::SplitGhost))
        .debug_selector(move || resize_id.into())
        .track_focus(&state.resize_focus)
        .role(Role::Splitter)
        .aria_label(spec.resize_label)
        .aria_description(spec.resize_tip)
        .when_some(rows_now, |h, rows| h.aria_numeric_value(rows as f64))
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
        .on_key_down(cx.listener(move |this: &mut P, ev: &KeyDownEvent, _, cx| {
            if state_of(this).on_resize_key(ev, cx) {
                cx.stop_propagation();
            }
        }))
        .on_double_click(cx.listener(move |this: &mut P, _, _, cx| state_of(this).set_rows(None, true, cx)));
    let composer_id = spec.composer_id;
    let toolbar_id = spec.toolbar_id;
    v_flex()
        .relative()
        .flex_none()
        .w_full()
        .px(layout::pad_x(cx))
        .py(gap)
        .gap(gap)
        // 위 경계 선은 높이 손잡이가 그린다(두 선이 맞닿지 않게 `border_t`를 또 주지 않는다 — docs/24 '구분선 규칙').
        .debug_selector(move || composer_id.into())
        .child(chips)
        .child(input_box)
        .child(h_flex().w_full().gap(gap).items_center().debug_selector(move || toolbar_id.into()).child(tools).child(send))
        .child(measure)
        .child(handle)
        .children(slash)
}

/// 도구 줄 왼쪽 묶음의 틀(남는 폭을 차지하고 넘치면 자른다 — 줄바꿈하지 않는다).
pub fn tools_row(cx: &App) -> Div {
    h_flex().flex_1().min_w_0().overflow_hidden().gap(layout::gap_xs(cx)).items_center()
}

/// 도구 줄 오른쪽(옵션·보내기) 묶음의 틀.
pub fn send_row(cx: &App) -> Div {
    h_flex().flex_none().gap(layout::gap_xs(cx)).items_center()
}
