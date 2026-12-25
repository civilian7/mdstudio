//! 잘린 이름 툴팁: 목록·트리 줄의 이름이 말줄임(…)으로 잘려 보일 때만 마우스를 올리면 전체 이름을 보인다.
//!
//! 쓰는 법: 이름 칸(`truncate`/`text_ellipsis` 인 div)에 `.relative()` 와 [`LabelProbe::element`] 를 붙이고, 줄(id 가 있는
//! div)에 `.tooltip_when(probe.tooltip(전체 이름))` 을 건다.
//!
//! 비용: 그릴 때는 이름 칸의 폭과 글꼴만 적어 둔다(모양 잡기 없음). 글자 모양 잡기는 툴팁 지연이 지나 보일 때 한 번만 한다 —
//! 큰 목록을 굴릴 때 줄마다 글자를 재지 않는다.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::*;

#[derive(Clone)]
struct Measure {
    width: Pixels,
    font: Font,
    size: Pixels,
}

/// 이름 칸 하나의 폭·글꼴을 적어 두는 자리(줄마다 하나, 그리기마다 새로).
#[derive(Clone, Default)]
pub struct LabelProbe(Rc<RefCell<Option<Measure>>>);

impl LabelProbe {
    pub fn new() -> Self {
        Self::default()
    }

    /// 이름 칸을 가득 채우는 보이지 않는 요소. 이름 칸은 `.relative()` 여야 한다. 그릴 때 칸의 폭과 상속된 글꼴을 적는다.
    pub fn element(&self) -> impl IntoElement {
        let slot = self.0.clone();
        canvas(
            move |bounds, window, _| {
                let style = window.text_style();
                let size = style.font_size.to_pixels(window.rem_size());
                *slot.borrow_mut() = Some(Measure { width: bounds.size.width, font: style.font(), size });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// `text` 가 적어 둔 칸 폭보다 넓으면(= 잘려 보이면) 참. 아직 그려지지 않았으면 거짓.
    pub fn is_truncated(&self, text: &SharedString, window: &Window) -> bool {
        let Some(m) = self.0.borrow().clone() else { return false };
        if text.is_empty() || text.contains('\n') {
            return false;
        }
        let run = TextRun { len: text.len(), font: m.font, color: Hsla::default(), background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(text.clone(), m.size, &[run], None);
        line.width > m.width + lumi_theme::layout::LINE / 2.
    }

    /// `tooltip_when` 에 넘길 빌더: 잘려 보일 때만 `text` 를 표준 툴팁으로.
    pub fn tooltip(&self, text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> Option<AnyView> + 'static {
        let probe = self.clone();
        let text: SharedString = text.into();
        move |window, cx| {
            if !probe.is_truncated(&text, window) {
                return None;
            }
            // 글만 든 표준 툴팁과 같은 모양. 시험이 찾도록 `trunc-tip-{전체 이름}` 표지를 단다
            let text = text.clone();
            Some(
                gpui_kit::component::tooltip::Tooltip::element(move |_, _| {
                    let t = text.clone();
                    div().debug_selector(move || format!("trunc-tip-{t}")).child(text.clone())
                })
                .build(window, cx),
            )
        }
    }
}
