// lumiStudio: 새 파일 (2026-11-06) — 목록 「모두 재기」를 프레임마다 시간 예산만큼 나눠 한다(MDStudio 미리보기 창).
//! `measure_all` 목록은 처음 그릴 때·`reset`·`remeasure_items`·폭이 바뀔 때 **모든 항목을 한 프레임에** 그려 재므로, 항목이
//! 수천 개인 목록(블록 2천 개 마크다운 미리보기: 1.3 초)은 그 프레임 동안 UI 스레드가 멈춘다. 예산을 걸면
//! ([`ListState::set_measure_budget`]) 한 프레임에 예산만큼만 재고 나머지는 다음 프레임에 이어 잰다(다음 프레임을 부탁한다).
//! 아직 안 잰 항목은 예전 높이 힌트(`remeasure_items` 가 남긴 것), 힌트가 없으면 잰 항목의 평균 높이로 셈하므로 스크롤 막대는
//! 처음부터 전체를 어림하고 재는 동안 실제 높이로 모인다. 예산이 없으면(기본) 예전과 같다.

use super::{ListItem, ListMeasuringBehavior, ListState, RenderItemFn, StateInner};
use crate::{App, AvailableSpace, Pixels, Size, Window, px, size};
use scheduler::Instant;
use std::time::Duration;
use sum_tree::SumTree;

impl ListState {
    /// 「모두 재기」(`measure_all`) 한 프레임의 시간 예산. `Some` 이면 예산을 넘긴 항목은 다음 프레임에 잰다, `None`(기본)이면
    /// 예전처럼 한 프레임에 모두. `measure_all` 이 아닌 목록에는 효과가 없다.
    pub fn set_measure_budget(&self, budget: Option<Duration>) {
        self.0.borrow_mut().measure_budget = budget;
    }

    /// 지금 「모두 재기」 시간 예산.
    pub fn measure_budget(&self) -> Option<Duration> {
        self.0.borrow().measure_budget
    }

    /// 아직 재지 않은 항목이 있다(예산으로 나눠 재는 중이거나 안 보인 항목).
    pub fn has_unmeasured_items(&self) -> bool {
        self.0.borrow().items.summary().unrendered_count > 0
    }
}

/// `layout_all_items` 의 예산판: 이미 잰 항목은 그대로, 안 잰 항목은 예산 안에서 앞에서부터 잰다. 남으면 다음 프레임에 이어 잰다.
pub(super) fn layout_all_items_budgeted(
    state: &mut StateInner,
    budget: Duration,
    available_width: Pixels,
    render_item: &mut RenderItemFn,
    window: &mut Window,
    cx: &mut App,
) {
    let start = Instant::now();
    let space = size(AvailableSpace::Definite(available_width), AvailableSpace::MinContent);
    let mut out = Vec::with_capacity(state.items.summary().count);
    let (mut sum, mut n, mut left) = (px(0.), 0usize, false);
    // 예산이 아무리 작아도 한 프레임에 적어도 하나는 잰다(끝이 나게)
    let mut fresh = 0usize;
    for (ix, item) in state.items.iter().enumerate() {
        if let Some(s) = item.size() {
            sum += s.height;
            n += 1;
            out.push(item.clone());
        } else if !left && (fresh == 0 || start.elapsed() < budget) {
            let s = render_item(ix, window, cx).layout_as_root(space, window, cx);
            sum += s.height;
            n += 1;
            fresh += 1;
            out.push(ListItem::Measured { size: s, focus_handle: item.focus_handle() });
        } else {
            left = true;
            out.push(item.clone());
        }
    }
    if left {
        // 힌트 없는 항목은 잰 것의 평균 높이로(스크롤 막대가 처음부터 전체를 어림하게)
        let avg = if n > 0 { sum / n as f32 } else { px(0.) };
        for item in &mut out {
            if let ListItem::Unmeasured { size_hint: hint @ None, .. } = item {
                *hint = Some(Size { width: px(0.), height: avg });
            }
        }
        state.measuring_behavior = ListMeasuringBehavior::Measure(false);
        window.request_animation_frame();
    }
    state.items = SumTree::from_iter(out, ());
}

// 시험: gpui-pre 의 lib 시험은 이 포크에서 빌드되지 않으므로(글꼴 자산·util_macros 없음) `gpui-component/crates/base/src/text/lumi_measure_budget.rs` 에 둔다.
