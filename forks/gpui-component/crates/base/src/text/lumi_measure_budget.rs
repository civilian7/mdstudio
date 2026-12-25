// lumiStudio: 새 파일 (2026-11-06) — 블록 「모두 재기」 시간 예산(MDStudio 미리보기 창, 블록 수천 개 문서의 첫 그리기 멈춤)
use std::time::Duration;

use super::TextViewState;

impl TextViewState {
    /// 블록 높이 「모두 재기」를 프레임마다 `budget` 만큼만 하고 나머지는 다음 프레임에 이어 잰다(`None` = 예전처럼 한 프레임에
    /// 모두, 기본). 블록이 수천 개인 문서를 처음 보이거나 다시 파싱해 바꿀 때 UI 스레드가 그 수만큼 멈추지 않게 한다 — 안 잰
    /// 블록은 예전 높이(같은 자리)나 잰 블록의 평균 높이로 어림하고, 스크롤 막대는 재는 동안 실제 높이로 모인다.
    pub fn set_measure_budget(&mut self, budget: Option<Duration>) {
        self.list_state.set_measure_budget(budget);
    }

    /// 지금 블록 높이 재기 시간 예산(블록이 아주 많아 보이는 것만 재는 목록으로 바뀌었으면 `None`).
    pub fn measure_budget(&self) -> Option<Duration> {
        self.list_state.measure_budget()
    }

    /// 아직 높이를 재지 않은 블록이 있다(예산으로 나눠 재는 중).
    pub fn has_unmeasured_blocks(&self) -> bool {
        self.list_state.has_unmeasured_items()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{AppContext as _, Context, IntoElement, ListAlignment, ListState, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, list, point, px, size};

    struct View(ListState);
    impl Render for View {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // 높이가 다른 항목(10·20·30px 차례로) — 평균 어림이 실제와 달라도 다 재면 정확히 모인다
            div().size_full().child(list(self.0.clone(), |ix, _, _| div().h(px(10. + (ix % 3) as f32 * 10.)).w_full().into_any_element()).w_full().h_full())
        }
    }

    const EXACT: f32 = 30. * 10. + 30. * 20. + 30. * 30.;

    /// 예산 없음 = 예전처럼 첫 그리기에 모두 잰다(포크 gpui 목록 `set_measure_budget`).
    #[gpui::test]
    fn list_without_budget_measures_everything_at_once(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(90, ListAlignment::Top, px(0.)).measure_all();
        let view = cx.update(|_, cx| cx.new(|_| View(state.clone())));
        cx.draw(point(px(0.), px(0.)), size(px(100.), px(100.)), |_, _| view.clone().into_any_element());
        assert!(!state.has_unmeasured_items());
        assert_eq!(state.max_offset_for_scrollbar().y, px(EXACT - 100.));
    }

    /// 예산이 0 이면 프레임마다 (보이는 것 + 하나씩) 재고, 그동안 스크롤 막대는 평균 높이로 전체를 어림하며, 끝나면 정확하다.
    /// 폭이 바뀌면 다시 나눠 재되 예전 높이를 힌트로 쓴다.
    #[gpui::test]
    fn list_budget_spreads_measuring_over_frames(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        let state = ListState::new(90, ListAlignment::Top, px(0.)).measure_all();
        state.set_measure_budget(Some(Duration::ZERO));
        let view = cx.update(|_, cx| cx.new(|_| View(state.clone())));
        let mut frames = 0;
        loop {
            cx.draw(point(px(0.), px(0.)), size(px(100.), px(100.)), |_, _| view.clone().into_any_element());
            frames += 1;
            let total = state.max_offset_for_scrollbar().y + px(100.);
            if frames == 1 {
                assert!(state.has_unmeasured_items(), "한 프레임에 모두 재지 않는다");
                // 안 잰 항목도 (잰 것의 평균으로) 셈한다 — 0 높이로 줄지 않는다
                assert!(total > px(EXACT * 0.5), "{total:?}");
            }
            if !state.has_unmeasured_items() {
                break;
            }
            assert!(frames < 200, "끝나지 않는다");
        }
        assert!(frames > 2 && frames <= 90, "{frames}");
        assert_eq!(state.max_offset_for_scrollbar().y, px(EXACT - 100.));
        // 폭이 바뀌면 다시 재기 시작 — 예전 높이를 힌트로 쓰므로 그 사이에도 전체 높이가 그대로다
        cx.draw(point(px(0.), px(0.)), size(px(120.), px(100.)), |_, _| view.clone().into_any_element());
        assert!(state.has_unmeasured_items());
        assert_eq!(state.max_offset_for_scrollbar().y, px(EXACT - 100.));
    }
}
