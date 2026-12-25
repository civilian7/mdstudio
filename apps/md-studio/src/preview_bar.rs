//! 큰 문서 구간 보기의 스크롤바 손잡이: 목록 높이(어림 + 그린 높이가 섞여 구간을 바꿀 때마다 변한다)가 아니라 **문서 줄 번호**로
//! 썸네일 자리와 크기를 정한다. 그래서 구간을 다시 만들어도 썸네일이 흔들리지 않고, 끄는 동안에도 목록 상태가 바뀌어 끌기가 끊기지
//! 않는다 — 끄는 값(줄)은 여기 적어 두고 미리보기가 틱마다 그 줄 둘레로 구간을 맞춘다(`Preview::follow_bar`).
//!
//! 가상 높이: 문서 한 줄 = `k` px(미리보기의 한 줄 높이 어림), 내용 높이 = 줄 수 × k, 보이는 높이 = 실제 화면 높이.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::scroll::ScrollbarHandle;
use gpui_kit::*;

struct Inner {
    doc_lines: Cell<usize>,
    k: Cell<f32>,
    /// 지금 미리보기 맨 위 문서 줄.
    top_line: Cell<f32>,
    viewport: Cell<Bounds<Pixels>>,
    /// 끌어서 가려는 줄(미리보기가 가져가면 비운다).
    target: Cell<Option<f32>>,
    /// 끄는 동안(과 놓은 뒤 구간이 맞춰질 때까지) 썸네일이 보일 줄.
    held: Cell<Option<f32>>,
    /// 놓은 뒤 구간이 맞춰진 시점의 맨 위 줄. 이 줄에서 크게 벗어나(휠·키로 굴림) 야 붙들어 둔 썸네일 자리를 푼다 —
    /// 맞춰진 직후 맨 위 줄은 블록 경계로 어림돼 놓은 자리와 조금 달라서, 바로 풀면 놓는 순간 썸네일이 튄다.
    anchor: Cell<Option<f32>>,
    dragging: Cell<bool>,
}

#[derive(Clone)]
pub(crate) struct LineBar(Rc<Inner>);

impl Default for LineBar {
    fn default() -> Self {
        Self(Rc::new(Inner {
            doc_lines: Cell::new(1),
            k: Cell::new(14.0),
            top_line: Cell::new(0.0),
            viewport: Cell::new(Bounds::default()),
            target: Cell::new(None),
            held: Cell::new(None),
            anchor: Cell::new(None),
            dragging: Cell::new(false),
        }))
    }
}

impl LineBar {
    /// 그리기 때 미리보기가 알려 주는 값.
    pub(crate) fn set_geometry(&self, doc_lines: usize, k: f32, top_line: Option<f32>, viewport: Bounds<Pixels>) {
        self.0.doc_lines.set(doc_lines.max(1));
        self.0.k.set(k.max(1.0));
        if let Some(t) = top_line {
            self.0.top_line.set(t);
        }
        self.0.viewport.set(viewport);
        // 붙들어 둔 자리는 사람이 다시 굴렸을 때만 푼다(반 화면 이상 벗어났을 때; 블록 높이를 다시 재서 생기는 작은 흔들림은 무시)
        if let Some(a) = self.0.anchor.get() {
            let view_lines = viewport.size.height.as_f32() / self.0.k.get();
            if (self.0.top_line.get() - a).abs() > (view_lines * 0.5).max(3.0) {
                self.0.held.set(None);
                self.0.anchor.set(None);
            }
        }
    }

    pub(crate) fn dragging(&self) -> bool {
        self.0.dragging.get()
    }

    /// 끌어서 가려는 줄을 가져간다(가져가면 비운다).
    pub(crate) fn take_target(&self) -> Option<f32> {
        self.0.target.take()
    }

    pub(crate) fn has_target(&self) -> bool {
        self.0.target.get().is_some()
    }

    /// 놓은 뒤 구간이 맞춰졌으면 그 자리를 기준(anchor)으로 삼는다 — 썸네일은 사람이 다시 굴릴 때까지 놓은 자리에 머문다.
    pub(crate) fn release_hold_if_settled(&self, settled: bool) {
        if settled && !self.0.dragging.get() && self.0.held.get().is_some() && self.0.anchor.get().is_none() {
            self.0.anchor.set(Some(self.0.top_line.get()));
        }
    }

    /// 시험: (썸네일 위치 0..=1, 끌고 있다, 지금 맨 위 줄, 줄 수).
    #[cfg(test)]
    pub(crate) fn probe(&self) -> (f32, bool, f32, usize) {
        let max = (self.content_size().height - self.viewport_bounds().size.height).as_f32().max(1.0);
        (-self.offset().y.as_f32() / max, self.dragging(), self.0.top_line.get(), self.0.doc_lines.get())
    }
}

impl ScrollbarHandle for LineBar {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.viewport.get()
    }

    fn offset(&self) -> Point<Pixels> {
        let line = self.0.held.get().unwrap_or_else(|| self.0.top_line.get());
        point(px(0.), px(-(line * self.0.k.get())))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let k = self.0.k.get();
        let max_line = self.0.doc_lines.get() as f32;
        let line = (-offset.y.as_f32() / k).clamp(0.0, max_line);
        self.0.held.set(Some(line));
        self.0.anchor.set(None);
        self.0.target.set(Some(line));
    }

    fn content_size(&self) -> Size<Pixels> {
        let vp = self.0.viewport.get();
        size(vp.size.width, px(self.0.doc_lines.get() as f32 * self.0.k.get()))
    }

    fn start_drag(&self) {
        self.0.dragging.set(true);
    }

    fn end_drag(&self) {
        self.0.dragging.set(false);
    }
}
