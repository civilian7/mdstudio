//! 열려 있는 화면(특히 모달 대화상자)이 언어 전환을 따르게 하는 공용 틀.
//!
//! 대화상자 본문 뷰의 문구는 그릴 때마다 `t!`로 읽고, 제목·설명은 대화상자 빌더(매 그리기마다 다시 불린다) 안에서 읽으면
//! 언어를 바꾼 뒤 다시 그릴 때 따라온다. 그렇게 할 수 없는 것 — **만들 때 한 번 넣은 입력란 플레이스홀더**처럼 상태가
//! 들고 있는 글 — 은 여기에 열쇠(문구 키)와 함께 등록해 두면 [`crate::set_language`]가 언어를 바꾼 뒤 [`relocalize`]로
//! 다시 건다. 입력란의 값·초점·선택은 건드리지 않는다(플레이스홀더만 바꾼다).
//!
//! 등록은 약한 참조라 대화상자가 닫혀 상태가 사라지면 다음 등록·전환 때 저절로 빠진다.

use gpui_kit::component::input::InputState;
use gpui_kit::*;

type Apply = Box<dyn Fn(&mut Window, &mut App) + 'static>;
type Alive = Box<dyn Fn(&App) -> bool + 'static>;

struct Hook {
    window: AnyWindowHandle,
    alive: Alive,
    apply: Apply,
}

#[derive(Default)]
struct Hooks(Vec<Hook>);

impl Global for Hooks {}

fn take(cx: &mut App) -> Hooks {
    if cx.has_global::<Hooks>() { cx.remove_global::<Hooks>() } else { Hooks::default() }
}

/// 언어가 바뀌면 `apply`를 부른다(그 창 안에서). `alive`가 거짓이 되면(상태가 사라짐) 빠진다.
pub fn on_language_change(window: &Window, cx: &mut App, alive: impl Fn(&App) -> bool + 'static, apply: impl Fn(&mut Window, &mut App) + 'static) {
    let hook = Hook { window: window.window_handle(), alive: Box::new(alive), apply: Box::new(apply) };
    let mut hooks = take(cx);
    hooks.0.retain(|h| (h.alive)(cx));
    hooks.0.push(hook);
    cx.set_global(hooks);
}

/// 입력란 플레이스홀더를 문구 키로 건다: 지금 언어로 넣고, 언어가 바뀌면 다시 넣는다.
pub fn placeholder_key(input: &Entity<InputState>, key: impl Into<String>, window: &mut Window, cx: &mut App) {
    let key: String = key.into();
    let text = lumi_i18n::t(&key);
    input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
    track_placeholder(input, key, window, cx);
}

/// 이미 넣은 플레이스홀더를 문구 키로 등록만 한다(`InputState::new(..).placeholder(t!(키))`로 만든 뒤).
pub fn track_placeholder(input: &Entity<InputState>, key: impl Into<String>, window: &Window, cx: &mut App) {
    let key: String = key.into();
    let weak = input.downgrade();
    let alive = weak.clone();
    on_language_change(
        window,
        cx,
        move |_| alive.upgrade().is_some(),
        move |window, cx| {
            if let Some(input) = weak.upgrade() {
                let text = lumi_i18n::t(&key);
                input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
            }
        },
    );
}

/// 등록된 글을 지금 언어로 다시 건다(언어 전환 뒤 [`crate::set_language`]가 부른다, 시험은 직접 부른다).
/// 살아 있는 등록 수를 돌려준다.
pub fn relocalize(cx: &mut App) -> usize {
    if !cx.has_global::<Hooks>() {
        return 0;
    }
    let mut hooks = take(cx);
    hooks.0.retain(|h| (h.alive)(cx));
    for h in &hooks.0 {
        let _ = h.window.update(cx, |_, window, cx| (h.apply)(window, cx));
    }
    // 다시 거는 사이 새로 등록된 것과 합친다
    hooks.0.extend(take(cx).0);
    let n = hooks.0.len();
    cx.set_global(hooks);
    n
}
