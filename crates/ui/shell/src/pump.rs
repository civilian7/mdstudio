//! 배경 일이 채널로 보내는 사건을 **주기마다 묶어** 화면에 넘긴다(찾기 창 — SQLStudio·MDStudio 가 같은 루프를 따로 갖고 있었다).
//!
//! 사건마다 화면을 다시 그리면 결과가 쏟아질 때 UI 가 멎는다. 주기(`every`)마다 쌓인 것을 한꺼번에 꺼내 한 번 넘긴다.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use gpui_kit::*;

/// `rx` 에 쌓인 사건을 `every` 마다 모두 꺼내 `apply` 에 넘긴다. `apply` 가 거짓을 돌려주거나, 보내는 쪽이 닫혔거나(마지막 묶음은
/// 넘긴 뒤), 화면이 사라지면 끝난다. 돌려준 `Task` 를 버리면 멈춘다.
pub fn drain_every<T: 'static, E: 'static>(
    rx: Receiver<E>,
    every: Duration,
    cx: &mut Context<T>,
    apply: impl Fn(&mut T, Vec<E>, &mut Context<T>) -> bool + 'static,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(every).await;
            let mut events = Vec::new();
            let mut closed = false;
            loop {
                match rx.try_recv() {
                    Ok(ev) => events.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        closed = true;
                        break;
                    }
                }
            }
            let alive = this.update(cx, |this, cx| apply(this, events, cx)).unwrap_or(false);
            if !alive || closed {
                break;
            }
        }
    })
}
