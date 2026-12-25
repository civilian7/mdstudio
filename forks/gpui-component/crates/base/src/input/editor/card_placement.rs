// lumiStudio: 새 파일 (2026-10-22) — 고정 진단 카드가 글을 덜 가리는 자리 고르기 (SQLStudio 문제 보기 3차)
//! 고정한 진단 카드(F8·스크롤바 눈금 누르기)는 마우스를 떼도 남으므로 그 둘레 글을 오래 가린다. 그래서 자리를
//! 위(기본, VS Code 와 같음)·아래·**옆**(그 줄들의 글 끝 오른쪽, 편집기 안) 가운데 **글을 가장 덜 가리는 곳**으로
//! 고른다. 가린 정도는 카드 사각형과 둘레 줄 글 사각형이 겹치는 넓이다. 같으면 위 → 아래 → 옆 순서.
//!
//! 마우스로 띄운 카드는 그대로 위/아래만 쓴다(옆에 두면 마우스가 문제 낱말에서 카드로 가는 길에 카드가 닫힌다).
//! 컴포넌트 층 `Popover::avoid_text`가 쓴다(계산만 여기 두어 이 크레이트에서 시험한다).

use gpui::{Bounds, Pixels, Point, Size, point, px};

/// 카드와 그 둘레에서 지킬 간격.
pub const SNAP_TO_EDGE: Pixels = px(8.);
/// 옆 자리에서 글 끝과 카드 사이 틈.
const BESIDE_GAP: Pixels = px(16.);
/// 옆 자리 카드의 가장 좁은 너비(이보다 좁아야 들어가면 옆 자리를 쓰지 않는다).
pub const MIN_BESIDE_WIDTH: Pixels = px(280.);

/// 고를 자리.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Beside,
}

/// 자리 고르기 입력(모두 창 좌표).
pub struct PlacementInput<'a> {
    /// 문제 범위(카드가 가리키는 글).
    pub trigger: Bounds<Pixels>,
    /// 위·아래 자리 카드 크기.
    pub size: Size<Pixels>,
    /// 창 크기.
    pub window: Size<Pixels>,
    /// 편집기 안쪽(옆 자리는 이 안에만 둔다).
    pub editor: Bounds<Pixels>,
    /// 둘레 줄들의 글 사각형(보이는 줄만).
    pub lines: &'a [Bounds<Pixels>],
}

/// 고른 자리.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub side: Side,
    pub origin: Point<Pixels>,
    /// 옆 자리면 카드 너비를 이만큼으로 줄여 다시 잰다.
    pub max_width: Option<Pixels>,
}

fn overlap(a: &Bounds<Pixels>, b: &Bounds<Pixels>) -> f32 {
    let w = (a.right().min(b.right()) - a.left().max(b.left())).max(px(0.));
    let h = (a.bottom().min(b.bottom()) - a.top().max(b.top())).max(px(0.));
    f32::from(w) * f32::from(h)
}

/// 카드가 가리는 글 넓이.
fn covered(card: &Bounds<Pixels>, lines: &[Bounds<Pixels>]) -> f32 {
    lines.iter().map(|l| overlap(card, l)).sum()
}

/// 위·아래 자리 x: 문제 왼쪽에 맞추고, 오른쪽이 모자라면 문제 오른쪽 끝에 맞춘다(원래 마우스 설명과 같음).
fn aligned_x(input: &PlacementInput) -> Pixels {
    let right_space = input.window.width - input.trigger.left() - SNAP_TO_EDGE;
    if input.size.width > right_space { input.trigger.right() - input.size.width } else { input.trigger.left() }
}

/// 옆 자리: 카드 높이 띠(문제 줄에서 아래로, 창 밑이면 위로 당김) 안 줄들의 글 끝 오른쪽, 편집기 안.
fn beside(input: &PlacementInput, height: Pixels) -> Option<(Point<Pixels>, Pixels)> {
    let top = input.trigger.top().min(input.window.height - SNAP_TO_EDGE - height).max(SNAP_TO_EDGE);
    let band = Bounds::new(point(input.editor.left(), top), gpui::size(input.editor.size.width, height));
    let text_right = input
        .lines
        .iter()
        .filter(|l| l.top() < band.bottom() && band.top() < l.bottom())
        .map(|l| l.right())
        .fold(input.trigger.right(), Pixels::max);
    let x = text_right + BESIDE_GAP;
    let width = input.editor.right() - SNAP_TO_EDGE - x;
    (width >= MIN_BESIDE_WIDTH.min(input.size.width)).then_some((point(x, top), width.min(input.size.width)))
}

/// 글을 가장 덜 가리는 자리. 위·아래가 창에 안 들어가고 옆도 없으면 `None`(부르는 쪽이 원래 규칙을 쓴다).
/// `beside_height`는 옆 자리에서 줄인 너비로 다시 잰 높이를 어림한 값(모르면 `size.height`).
pub fn place(input: &PlacementInput, beside_height: Pixels) -> Option<Placement> {
    let size = input.size;
    let x = aligned_x(input);
    let mut candidates: Vec<(Placement, Bounds<Pixels>)> = Vec::new();
    if size.height <= input.trigger.top() - SNAP_TO_EDGE {
        let origin = point(x, input.trigger.top() - size.height);
        candidates.push((Placement { side: Side::Above, origin, max_width: None }, Bounds::new(origin, size)));
    }
    if input.trigger.bottom() + size.height <= input.window.height - SNAP_TO_EDGE {
        let origin = point(x, input.trigger.bottom());
        candidates.push((Placement { side: Side::Below, origin, max_width: None }, Bounds::new(origin, size)));
    }
    if let Some((origin, width)) = beside(input, beside_height) {
        let rect = Bounds::new(origin, gpui::size(width, beside_height));
        candidates.push((Placement { side: Side::Beside, origin, max_width: Some(width) }, rect));
    }
    // 같은 넓이면 넣은 순서(위 → 아래 → 옆)가 이긴다: min_by 는 같으면 앞의 것.
    candidates
        .into_iter()
        .map(|(p, rect)| (covered(&rect, input.lines), p))
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    fn line(row: usize, chars: usize) -> Bounds<Pixels> {
        // 편집기 글 시작 x=60, 줄 높이 20, 글자 8px. 0번 줄 y=100.
        Bounds::new(point(px(60.), px(100. + 20. * row as f32)), size(px(8. * chars as f32), px(20.)))
    }

    fn input<'a>(trigger: Bounds<Pixels>, lines: &'a [Bounds<Pixels>]) -> PlacementInput<'a> {
        PlacementInput {
            trigger,
            size: size(px(320.), px(90.)),
            window: size(px(1400.), px(900.)),
            editor: Bounds::new(point(px(40.), px(100.)), size(px(1000.), px(600.))),
            lines,
        }
    }

    #[test]
    fn prefers_above_when_it_hides_nothing() {
        // 위에 빈 자리(창 위쪽 도구 모음 쪽)가 넉넉하고 글이 없다 → 위
        let lines: Vec<_> = (0..10).map(|r| line(r, 30)).collect();
        let trigger = Bounds::new(point(px(100.), lines[0].top()), size(px(40.), px(20.)));
        let p = place(&input(trigger, &lines), px(90.)).unwrap();
        assert_eq!(p.side, Side::Above);
        assert_eq!(p.origin, point(px(100.), px(10.)));
    }

    #[test]
    fn goes_beside_short_lines_instead_of_covering_them() {
        // 6번 줄 문제: 위·아래 모두 글을 가리지만 줄들이 짧아 옆(글 끝 오른쪽)은 아무것도 안 가린다
        let lines: Vec<_> = (0..20).map(|r| line(r, 30)).collect();
        let trigger = Bounds::new(point(px(100.), lines[6].top()), size(px(40.), px(20.)));
        let p = place(&input(trigger, &lines), px(90.)).unwrap();
        assert_eq!(p.side, Side::Beside);
        assert_eq!(p.origin, point(px(60. + 240. + 16.), lines[6].top()));
        assert_eq!(p.max_width, Some(px(320.)));
        // 둘레 줄이 편집기 끝까지 길면 옆 자리가 없다 → 덜 가리는 위·아래 중 하나(같으면 위)
        let long: Vec<_> = (0..20).map(|r| line(r, 120)).collect();
        let p = place(&input(trigger, &long), px(90.)).unwrap();
        assert_eq!(p.side, Side::Above);
    }

    #[test]
    fn below_when_lines_above_are_longer() {
        // 위 줄들은 길고(가림 많음) 아래는 비었다 → 아래. 옆은 위 줄이 띠에 없어도 문제 줄 오른쪽이라 가리지 않지만
        // 같은 0 이면 아래가 먼저다.
        let mut lines: Vec<_> = (0..6).map(|r| line(r, 120)).collect();
        lines.push(line(6, 10));
        let trigger = Bounds::new(point(px(60.), lines[6].top()), size(px(80.), px(20.)));
        let p = place(&input(trigger, &lines), px(90.)).unwrap();
        assert_eq!(p.side, Side::Below);
    }

    #[test]
    fn nothing_fits() {
        let lines = [line(0, 10)];
        let mut i = input(Bounds::new(point(px(60.), px(4.)), size(px(40.), px(20.))), &lines);
        i.window = size(px(300.), px(60.));
        i.editor = Bounds::new(point(px(0.), px(0.)), size(px(300.), px(60.)));
        assert!(place(&i, px(90.)).is_none());
    }
}
