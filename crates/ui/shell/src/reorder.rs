//! 끌어서 순서 바꾸기 공용 부품(활동 바 단추·사용자 지정 대화상자 목록·상태 표시줄 칩).
//!
//! - **끌기 값** [`ReorderDrag`]은 `scope`(같은 목록 이름)·`from`(끈 항목 위치)·`key`(항목 ID)를 가진다. 같은 `scope` 안에서만 받는다
//!   — 활동 바 빠른 동작 ↔ 관리, 상태 표시줄 구역끼리, 패널 끌기(`DragPanel`)와는 값 종류가 달라 서로 간섭하지 않는다.
//! - [`attach_source`]는 항목에 끌기를 단다(누르기만 하면 그대로 클릭이고, 끌기는 GPUI 이동 임계값을 넘어야 시작한다).
//!   끄는 동안 탭 모양 작은 상자를 마우스 밑에 그린다.
//! - [`attach_target`]은 놓을 자리(= 그 항목 **앞**)를 단다: 끄는 동안 2px 주색 막대(세로 목록은 위, 가로 줄은 왼쪽)를 그리고, 놓으면
//!   `(from, to)`를 처리기에 준다. 제자리·바로 뒤 자리와 `allowed`가 거절한 자리는 막대도 처리도 없다.
//! - [`auto_scroll`]: 끄는 중 포인터가 목록 가장자리(한 줄 높이/너비 띠)에 오면 그 방향으로 자동 스크롤한다(가장자리에 가까울수록,
//!   목록 밖으로 나갈수록 빠르다). 끌기를 놓거나 Esc 로 멈추면 멈춘다. 목록 스크롤 핸들이 있는 곳에 단다(대화상자 목록·문서 탭 줄·파일 탐색기).
//!   끄는 중 포인터가 그 목록 위에 있으면 키보드로도 스크롤한다: 세로 목록 ↑/↓, 가로 줄 ←/→ = 한 줄(띠 두께), PgUp/PgDn = 한 쪽
//!   (마우스는 누른 채 — 키 가로채기가 받으므로 초점이 어디 있든 끄는 동안에만, 수정 키 없이).
//! - Esc: 끄는 중 Esc 는 끌기를 멈춘다(GPUI 는 멈추지 않는다) — [`install`]이 건 키 가로채기가 [`cancel_active`]를 부른다.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::*;

use crate::chrome;

/// 끌고 있는 항목.
#[derive(Clone)]
pub struct ReorderDrag {
    pub scope: SharedString,
    pub from: usize,
    pub key: SharedString,
    icon: Option<IconName>,
    label: SharedString,
}

impl ReorderDrag {
    /// `to`(그 항목 앞) 자리에 놓으면 실제로 움직이는가.
    pub fn moves_to(&self, scope: &str, to: usize) -> bool {
        self.scope == scope && to != self.from && to != self.from + 1
    }
}

/// 끄는 동안 마우스 밑 상자.
struct Ghost {
    icon: Option<IconName>,
    label: SharedString,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        chrome::tab_drag_ghost(self.icon.clone().map(Icon::new), self.label.clone(), cx).debug_selector(|| "lumi-shell-reorder-ghost".to_string())
    }
}

gpui_kit::actions!(
    lumi_reorder,
    [
        /// 키보드로 한 칸 앞(왼쪽·위)으로.
        MoveBack,
        /// 키보드로 한 칸 뒤(오른쪽·아래)로.
        MoveForward,
    ]
);

/// 가로 줄(상태 표시줄 칩)의 항목 키 문맥: Alt+←/→.
pub const KEY_CONTEXT_H: &str = "LumiReorderH";
/// 세로 줄(활동 바 단추)의 항목 키 문맥: Alt+↑/↓.
pub const KEY_CONTEXT_V: &str = "LumiReorderV";

/// 끌기 중 표시(Esc 가 본다).
#[derive(Clone, Default)]
pub struct ReorderActive(pub Rc<Cell<bool>>);

impl Global for ReorderActive {}

fn flag(cx: &mut App) -> Rc<Cell<bool>> {
    if !cx.has_global::<ReorderActive>() {
        cx.set_global(ReorderActive::default());
    }
    cx.global::<ReorderActive>().0.clone()
}

/// 끌기를 단다. `enabled`가 거짓이면(배치 잠금) 그대로 돌려준다.
pub fn attach_source(
    el: Stateful<Div>,
    enabled: bool,
    scope: impl Into<SharedString>,
    from: usize,
    key: impl Into<SharedString>,
    icon: Option<IconName>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    if !enabled {
        return el;
    }
    let drag = ReorderDrag { scope: scope.into(), from, key: key.into(), icon: icon.clone(), label: label.into() };
    el.on_drag(drag, move |d, _, _, cx| {
        flag(cx).set(true);
        cx.stop_propagation();
        let (icon, label) = (d.icon.clone(), d.label.clone());
        cx.new(|_| Ghost { icon, label })
    })
}

/// 놓을 자리(그 항목 앞)를 단다. `vertical`이면 위쪽, 아니면 왼쪽에 막대. `allowed(from, to)`가 거짓이면 표식·처리 없음.
pub fn attach_target(
    el: Stateful<Div>,
    scope: impl Into<SharedString>,
    to: usize,
    vertical: bool,
    accent: Hsla,
    allowed: Rc<dyn Fn(usize, usize, &App) -> bool>,
    on_drop: Rc<dyn Fn(usize, usize, &mut Window, &mut App)>,
) -> Stateful<Div> {
    let scope: SharedString = scope.into();
    let (s_over, s_drop, a_over, a_drop) = (scope.clone(), scope, allowed.clone(), allowed);
    el.drag_over::<ReorderDrag>(move |s, d, _, cx| {
        if d.moves_to(&s_over, to) && a_over(d.from, to, cx) {
            if vertical { s.border_t_2().border_color(accent) } else { s.border_l_2().border_color(accent) }
        } else {
            s
        }
    })
    .on_drop(move |d: &ReorderDrag, window, cx| {
        flag(cx).set(false);
        cx.stop_propagation();
        if d.moves_to(&s_drop, to) && a_drop(d.from, to, cx) {
            on_drop(d.from, to, window, cx);
        }
    })
}

/// 가로 줄용 놓을 자리: 그 항목 **자리**로 옮긴다(오른쪽으로 끌면 그 항목 뒤, 왼쪽으로 끌면 앞). 표식은 놓일 쪽 2px 주색 막대.
/// 처리기는 `(from, to)` = 옮길 위치와 그 항목 위치(= 빼서 `to`에 넣기)를 받는다.
pub fn attach_slot_target(
    el: Stateful<Div>,
    scope: impl Into<SharedString>,
    to: usize,
    accent: Hsla,
    on_drop: Rc<dyn Fn(usize, usize, &mut Window, &mut App)>,
) -> Stateful<Div> {
    let scope: SharedString = scope.into();
    let (s_over, s_drop) = (scope.clone(), scope);
    el.drag_over::<ReorderDrag>(move |s, d, _, _| {
        if d.scope != s_over || d.from == to {
            s
        } else if d.from < to {
            s.border_r_2().border_color(accent)
        } else {
            s.border_l_2().border_color(accent)
        }
    })
    .on_drop(move |d: &ReorderDrag, window, cx| {
        flag(cx).set(false);
        cx.stop_propagation();
        if d.scope == s_drop && d.from != to {
            on_drop(d.from, to, window, cx);
        }
    })
}

/// 자동 스크롤 한 번(틱)의 최대 이동량(px).
pub const AUTO_SCROLL_MAX_STEP: f32 = 18.0;
const AUTO_SCROLL_TICK: Duration = Duration::from_millis(16);

/// 포인터 위치 `pos`가 `[start, end]` 목록의 가장자리 띠(`zone`)에 들면 틱당 이동량(px, 음수 = 시작 쪽, 양수 = 끝 쪽).
/// 띠 가장자리에서 0, 목록 가장자리에서 최대, 목록 밖으로 나가면(최대 한 띠 폭까지) 더 빠르다. 띠 밖이면 0.
pub fn edge_speed(pos: f32, start: f32, end: f32, zone: f32) -> f32 {
    if zone <= 0.0 || end <= start {
        return 0.0;
    }
    let zone = zone.min((end - start) / 2.0);
    let ratio = |depth: f32| (depth / zone).clamp(0.0, 2.0) * AUTO_SCROLL_MAX_STEP;
    if pos < start + zone {
        -ratio(start + zone - pos)
    } else if pos > end - zone {
        ratio(pos - (end - zone))
    } else {
        0.0
    }
}

/// 스크롤 핸들을 `delta`(px, 양수 = 끝 쪽)만큼 옮긴다(범위 안으로). 실제로 움직였으면 `true`.
pub fn scroll_by(handle: &ScrollHandle, vertical: bool, delta: f32) -> bool {
    let off = handle.offset();
    let max = handle.max_offset();
    let (cur, max) = if vertical { (off.y.as_f32(), max.y.as_f32()) } else { (off.x.as_f32(), max.x.as_f32()) };
    let next = (cur - delta).clamp(-max.max(0.0), 0.0);
    if (next - cur).abs() < 0.01 {
        return false;
    }
    handle.set_offset(if vertical { point(off.x, px(next)) } else { point(px(next), off.y) });
    true
}

#[derive(Default)]
struct AutoState {
    speed: Cell<f32>,
    running: Cell<bool>,
}

/// 끄는 중 포인터가 올라 있는 자동 스크롤 목록(끄는 중 키보드 스크롤 대상). [`auto_scroll`]이 끌기 이동마다 맞춘다.
#[derive(Clone)]
struct DragScrollTarget {
    /// 목록 표지(그 목록 `AutoState`의 주소 — 포인터가 나가면 자기 것일 때만 지운다).
    key: usize,
    window: AnyWindowHandle,
    handle: ScrollHandle,
    vertical: bool,
    bounds: Bounds<Pixels>,
    line: f32,
}

#[derive(Clone, Default)]
struct DragScrollGlobal(Option<DragScrollTarget>);

impl Global for DragScrollGlobal {}

/// 끄는 중 키 → 스크롤 양(px, 양수 = 끝 쪽). 세로 목록은 ↑/↓, 가로 줄은 ←/→ 가 한 줄(`line`), PgUp/PgDn 은 한 쪽(`page`).
/// 그 밖의 키는 `None`(그대로 흘려보낸다).
pub fn drag_key_scroll(key: &str, vertical: bool, line: f32, page: f32) -> Option<f32> {
    match (key, vertical) {
        ("up", true) | ("left", false) => Some(-line),
        ("down", true) | ("right", false) => Some(line),
        ("pageup", _) => Some(-page),
        ("pagedown", _) => Some(page),
        _ => None,
    }
}

/// 끄는 중이고 포인터가 자동 스크롤 목록 위에 있으면 키로 그 목록을 스크롤한다. 처리했으면 `true`.
fn key_scroll_active(key: &str, window: &mut Window, cx: &mut App) -> bool {
    if !cx.has_active_drag() {
        return false;
    }
    let Some(t) = cx.try_global::<DragScrollGlobal>().and_then(|g| g.0.clone()) else { return false };
    if t.window != window.window_handle() || !t.bounds.contains(&window.mouse_position()) {
        return false;
    }
    let extent = if t.vertical { t.bounds.size.height } else { t.bounds.size.width }.as_f32();
    let Some(delta) = drag_key_scroll(key, t.vertical, t.line, (extent - t.line).max(t.line)) else { return false };
    if scroll_by(&t.handle, t.vertical, delta) {
        window.refresh();
    }
    true
}

/// 끄는 중(`T` 끌기 값) 포인터가 목록 가장자리 띠에 오면 자동 스크롤한다. `handle`은 같은 요소에 `track_scroll`로 건 핸들.
/// `zone` = 띠 두께(보통 목록 한 줄 높이), `vertical` = 세로 목록. 포인터가 직교 방향으로 목록을 벗어나 있으면 하지 않는다.
pub fn auto_scroll<T: 'static, E: InteractiveElement>(el: E, handle: &ScrollHandle, vertical: bool, zone: Pixels) -> E {
    let state = Rc::new(AutoState::default());
    let handle = handle.clone();
    el.on_drag_move::<T>(move |ev, window, cx| {
        let (b, p) = (ev.bounds, ev.event.position);
        let (pos, start, end, cross_ok) = if vertical {
            (p.y.as_f32(), b.top().as_f32(), b.bottom().as_f32(), p.x >= b.left() && p.x <= b.right())
        } else {
            (p.x.as_f32(), b.left().as_f32(), b.right().as_f32(), p.y >= b.top() && p.y <= b.bottom())
        };
        let v = if cross_ok { edge_speed(pos, start, end, zone.as_f32()) } else { 0.0 };
        // 끄는 중 키보드 스크롤 대상: 포인터가 이 목록 안이면 이것, 나가면(자기 것일 때만) 지운다
        let key = Rc::as_ptr(&state) as usize;
        if b.contains(&p) {
            let t = DragScrollTarget { key, window: window.window_handle(), handle: handle.clone(), vertical, bounds: b, line: zone.as_f32() };
            cx.set_global(DragScrollGlobal(Some(t)));
        } else if cx.try_global::<DragScrollGlobal>().and_then(|g| g.0.as_ref()).is_some_and(|t| t.key == key) {
            cx.set_global(DragScrollGlobal(None));
        }
        state.speed.set(v);
        if v != 0.0 && !state.running.replace(true) {
            let (st, h) = (state.clone(), handle.clone());
            window
                .spawn(cx, async move |cx| {
                    loop {
                        cx.background_executor().timer(AUTO_SCROLL_TICK).await;
                        let go = cx
                            .update(|window, cx| {
                                let v = st.speed.get();
                                if v == 0.0 || !cx.has_active_drag() {
                                    return false;
                                }
                                if scroll_by(&h, vertical, v) {
                                    window.refresh();
                                }
                                true
                            })
                            .unwrap_or(false);
                        if !go {
                            break;
                        }
                    }
                    st.speed.set(0.0);
                    st.running.set(false);
                })
                .detach();
        }
    })
}

/// Esc 가로채기를 건다. [`crate::init`]이 한 번 부른다. Esc 는 대화상자 `Cancel` 바인딩(액션)이 키 입력 이벤트보다 먼저 처리되므로
/// 요소의 `capture_key_down`으로는 못 막고, 앱 단축키보다 먼저 받는 `App::intercept_keystrokes`를 쓴다.
pub(crate) fn install(cx: &mut App) {
    // 키보드 대안(D4): 상태 표시줄 칩·활동 바 단추에 초점이 있을 때 Alt+←/→(가로) · Alt+↑/↓(세로)로 한 칸 옮긴다.
    // 앱 전역 Alt+←/→(이전·다음 탭)보다 더 깊은 키 문맥이라 이긴다(키 입력 처리기는 바인딩 뒤라 못 쓴다).
    cx.bind_keys([
        KeyBinding::new("alt-left", MoveBack, Some(KEY_CONTEXT_H)),
        KeyBinding::new("alt-right", MoveForward, Some(KEY_CONTEXT_H)),
        KeyBinding::new("alt-up", MoveBack, Some(KEY_CONTEXT_V)),
        KeyBinding::new("alt-down", MoveForward, Some(KEY_CONTEXT_V)),
    ]);
    cx.intercept_keystrokes(|ev, window, cx| {
        if ev.keystroke.key == "escape" && cancel_active(window, cx) {
            cx.stop_propagation();
        } else if !ev.keystroke.modifiers.modified() && key_scroll_active(&ev.keystroke.key, window, cx) {
            // 끄는 중 키보드 스크롤: 포인터가 올라 있는 목록을 ↑/↓(가로 줄 ←/→)·PgUp/PgDn 으로(마우스는 누른 채)
            cx.stop_propagation();
        }
    })
    .detach();
}

/// 끄는 중이면 멈춘다(Esc). 멈췄으면 `true`.
pub fn cancel_active(window: &mut Window, cx: &mut App) -> bool {
    let active = cx.has_active_drag() && cx.try_global::<ReorderActive>().is_some_and(|f| f.0.get());
    if active {
        cx.stop_active_drag(window);
        flag(cx).set(false);
    }
    active
}

/// 배치 잠금 상태(작업 창이 그릴 때마다 맞춘다): 잠그면 상태 표시줄 칩 끌기도 꺼진다.
#[derive(Clone, Copy, Default)]
struct Locked(bool);

impl Global for Locked {}

pub fn set_locked(cx: &mut App, locked: bool) {
    if cx.try_global::<Locked>().map(|l| l.0) != Some(locked) {
        cx.set_global(Locked(locked));
    }
}

pub fn is_locked(cx: &App) -> bool {
    cx.try_global::<Locked>().is_some_and(|l| l.0)
}

/// 끝난 끌기의 표시를 지운다(작업 창이 그릴 때 부른다).
pub fn clear_if_idle(cx: &mut App) {
    if !cx.has_active_drag() && cx.has_global::<ReorderActive>() {
        cx.global::<ReorderActive>().0.set(false);
    }
}

/// `items[from]`을 `to`(원래 위치 기준 "그 항목 앞", 길이면 맨 뒤) 앞으로 옮긴다. 옮긴 뒤의 위치를 돌려준다.
pub fn move_before<T>(items: &mut Vec<T>, from: usize, to: usize) -> usize {
    let item = items.remove(from);
    let at = if to > from { to - 1 } else { to };
    items.insert(at.min(items.len()), item);
    at
}

#[cfg(test)]
mod tests {
    use super::{ReorderDrag, move_before};

    #[test]
    fn slot_semantics_match_remove_insert() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        let x = v.remove(0);
        v.insert(2, x);
        assert_eq!(v, ['b', 'c', 'a', 'd']);
    }

    #[test]
    fn move_before_uses_original_positions() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        assert_eq!(move_before(&mut v, 0, 3), 2);
        assert_eq!(v, ['b', 'c', 'a', 'd']);
        let mut v = vec!['a', 'b', 'c', 'd'];
        assert_eq!(move_before(&mut v, 3, 1), 1);
        assert_eq!(v, ['a', 'd', 'b', 'c']);
        let mut v = vec!['a', 'b', 'c'];
        assert_eq!(move_before(&mut v, 0, 3), 2, "맨 뒤");
        assert_eq!(v, ['b', 'c', 'a']);
    }

    #[test]
    fn edge_speed_grows_toward_the_edge_and_stops_in_the_middle() {
        use super::{AUTO_SCROLL_MAX_STEP as MAX, edge_speed};
        // 목록 0..200, 띠 20
        assert_eq!(edge_speed(100.0, 0.0, 200.0, 20.0), 0.0, "가운데");
        assert_eq!(edge_speed(20.0, 0.0, 200.0, 20.0), 0.0, "띠 가장자리");
        assert!(edge_speed(10.0, 0.0, 200.0, 20.0) < 0.0 && edge_speed(190.0, 0.0, 200.0, 20.0) > 0.0, "방향");
        assert!((edge_speed(0.0, 0.0, 200.0, 20.0) + MAX).abs() < 0.001, "목록 가장자리 = 최대");
        assert!(edge_speed(5.0, 0.0, 200.0, 20.0).abs() > edge_speed(15.0, 0.0, 200.0, 20.0).abs(), "가까울수록 빠름");
        assert!(edge_speed(-10.0, 0.0, 200.0, 20.0).abs() > MAX, "밖으로 나가면 더 빠름");
        assert!(edge_speed(-1000.0, 0.0, 200.0, 20.0).abs() <= 2.0 * MAX + 0.001, "상한");
        assert_eq!(edge_speed(5.0, 0.0, 0.0, 20.0), 0.0, "빈 목록");
    }

    #[test]
    fn drag_keys_scroll_by_line_and_page() {
        use super::drag_key_scroll as k;
        assert_eq!(k("down", true, 20.0, 180.0), Some(20.0));
        assert_eq!(k("up", true, 20.0, 180.0), Some(-20.0));
        assert_eq!(k("right", false, 20.0, 180.0), Some(20.0), "가로 줄은 ←/→");
        assert_eq!(k("left", false, 20.0, 180.0), Some(-20.0));
        assert_eq!(k("left", true, 20.0, 180.0), None, "세로 목록의 ←/→ 는 흘려보냄");
        assert_eq!(k("down", false, 20.0, 180.0), None, "가로 줄의 ↑/↓ 는 흘려보냄");
        assert_eq!(k("pagedown", false, 20.0, 180.0), Some(180.0));
        assert_eq!(k("pageup", true, 20.0, 180.0), Some(-180.0));
        assert_eq!(k("a", true, 20.0, 180.0), None);
    }

    #[test]
    fn same_place_does_not_move() {
        let d = ReorderDrag { scope: "s".into(), from: 2, key: "k".into(), icon: None, label: "l".into() };
        assert!(!d.moves_to("s", 2) && !d.moves_to("s", 3), "제자리·바로 뒤");
        assert!(d.moves_to("s", 0) && d.moves_to("s", 4));
        assert!(!d.moves_to("other", 0), "다른 목록");
    }
}
