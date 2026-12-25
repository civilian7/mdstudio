// lumiStudio: 새 파일 (2026-11-03) — 들여쓰기 안내선 모양(실선·점선 여러 종류). 앱 전체 설정(편집기 공통).
//!
//! 점선은 줄(행)마다 처음부터 다시 시작해 글을 따라 스크롤된다(스크롤 때 점이 기어 다니지 않음).

use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{Pixels, px};

/// 안내선 모양.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndentGuideStyle {
    /// 실선.
    #[default]
    Solid,
    /// 점선(1px 점, 2px 간격).
    Dotted,
    /// 파선(3px 선, 3px 간격).
    Dashed,
    /// 긴 파선(6px 선, 3px 간격).
    LongDashed,
    /// 일점쇄선(선·점 반복).
    DashDot,
}

impl IndentGuideStyle {
    pub const ALL: [IndentGuideStyle; 5] = [Self::Solid, Self::Dotted, Self::Dashed, Self::LongDashed, Self::DashDot];

    /// 설정 파일 값.
    pub fn id(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Dotted => "dotted",
            Self::Dashed => "dashed",
            Self::LongDashed => "long_dashed",
            Self::DashDot => "dash_dot",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// 켜짐·꺼짐 길이 반복(px). 실선은 `None`.
    fn pattern(self) -> Option<&'static [f32]> {
        match self {
            Self::Solid => None,
            Self::Dotted => Some(&[1., 2.]),
            Self::Dashed => Some(&[3., 3.]),
            Self::LongDashed => Some(&[6., 3.]),
            Self::DashDot => Some(&[5., 2., 1., 2.]),
        }
    }

    fn to_u8(self) -> u8 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u8
    }
}

static STYLE: AtomicU8 = AtomicU8::new(0);

/// 앱 전체 안내선 모양을 정한다(다음 그리기부터).
pub fn set_indent_guide_style(style: IndentGuideStyle) {
    STYLE.store(style.to_u8(), Ordering::Relaxed);
}

/// 지금 안내선 모양.
pub fn indent_guide_style() -> IndentGuideStyle {
    IndentGuideStyle::ALL.get(STYLE.load(Ordering::Relaxed) as usize).copied().unwrap_or_default()
}

/// 세로 선분 `(위, 아래)`를 모양에 맞게 쪼갠다. 실선은 그대로. 줄 높이마다 무늬를 다시 시작한다.
pub(super) fn dash_segments(style: IndentGuideStyle, top: Pixels, bottom: Pixels, line_height: Pixels) -> Vec<(Pixels, Pixels)> {
    let Some(pattern) = style.pattern() else {
        return vec![(top, bottom)];
    };
    let lh = f32::from(line_height).max(1.);
    let (top, bottom) = (f32::from(top), f32::from(bottom));
    let mut out = Vec::new();
    let mut row = top;
    while row < bottom - 0.01 {
        let end = (row + lh).min(bottom);
        let mut y = row;
        let mut i = 0;
        while y < end {
            let len = pattern[i % pattern.len()];
            if i % 2 == 0 {
                out.push((px(y), px((y + len).min(end))));
            }
            y += len;
            i += 1;
        }
        row += lh;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_is_untouched() {
        assert_eq!(dash_segments(IndentGuideStyle::Solid, px(0.), px(50.), px(10.)), vec![(px(0.), px(50.))]);
    }

    #[test]
    fn dashes_restart_every_row_and_stay_inside() {
        let d = dash_segments(IndentGuideStyle::Dashed, px(0.), px(20.), px(10.));
        // 줄 높이 10: 선 3 + 간격 3 + 선 3(+1 남음) → 줄마다 (0,3)(6,9)
        let f: Vec<(f32, f32)> = d.iter().map(|(a, b)| (f32::from(*a), f32::from(*b))).collect();
        assert_eq!(f, vec![(0., 3.), (6., 9.), (10., 13.), (16., 19.)]);
        for (a, b) in &d {
            assert!(f32::from(*b) <= 20. && a < b);
        }
        // 끝이 줄 중간이어도 넘지 않는다
        let d = dash_segments(IndentGuideStyle::LongDashed, px(0.), px(4.), px(10.));
        assert_eq!(d, vec![(px(0.), px(4.))]);
    }

    #[test]
    fn id_round_trip_and_global() {
        for s in IndentGuideStyle::ALL {
            assert_eq!(IndentGuideStyle::from_id(s.id()), Some(s));
        }
        assert_eq!(IndentGuideStyle::from_id("wavy"), None);
        set_indent_guide_style(IndentGuideStyle::DashDot);
        assert_eq!(indent_guide_style(), IndentGuideStyle::DashDot);
        set_indent_guide_style(IndentGuideStyle::Solid);
    }
}
