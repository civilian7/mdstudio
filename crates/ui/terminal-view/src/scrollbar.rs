//! 터미널 스크롤바 계산(순수). 스크롤백 위치 표시와 끌기가 같은 식을 쓴다.
//!
//! 막대 길이는 `트랙 × 화면 줄 수 / 전체 줄 수`(최소 `min_thumb`), 막대 위치는 `올려 본 줄 수 offset`(0 = 맨 아래)에 선형이다:
//! offset = history 이면 막대가 맨 위, 0 이면 맨 아래. 대체 화면(vim 등)과 스크롤백이 없으면 막대가 없다.

/// 막대 자리(트랙 안 y 와 길이).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    pub track: f32,
    pub top: f32,
    pub len: f32,
}

/// 막대 모양. 스크롤백이 없으면 `None`.
pub fn geometry(track: f32, rows: usize, history: usize, offset: usize, min_thumb: f32) -> Option<Geom> {
    if history == 0 || track <= 0.0 {
        return None;
    }
    let total = (history + rows) as f32;
    let len = (track * rows as f32 / total).max(min_thumb).min(track);
    let frac = 1.0 - (offset.min(history) as f32 / history as f32);
    Some(Geom { track, top: frac * (track - len), len })
}

/// 막대 위쪽 y 를 끌어 둔 자리에서 올려 볼 줄 수.
pub fn offset_for_top(g: &Geom, top: f32, history: usize) -> usize {
    let room = g.track - g.len;
    if room <= 0.0 || history == 0 {
        return 0;
    }
    let frac = (top / room).clamp(0.0, 1.0);
    ((1.0 - frac) * history as f32).round() as usize
}

/// 트랙 안 y 를 눌렀을 때.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// 막대를 잡았다(막대 위쪽에서 눌린 곳까지의 거리).
    Thumb { grab: f32 },
    /// 막대 위쪽을 눌렀다 = 한 화면 위로.
    PageUp,
    /// 막대 아래쪽을 눌렀다 = 한 화면 아래로.
    PageDown,
}

pub fn hit(g: &Geom, y: f32) -> Hit {
    if y < g.top {
        Hit::PageUp
    } else if y > g.top + g.len {
        Hit::PageDown
    } else {
        Hit::Thumb { grab: y - g.top }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_history_means_no_bar() {
        assert_eq!(geometry(300.0, 24, 0, 0, 10.0), None);
    }

    #[test]
    fn thumb_follows_the_offset_linearly() {
        let bottom = geometry(300.0, 20, 80, 0, 10.0).unwrap();
        let top = geometry(300.0, 20, 80, 80, 10.0).unwrap();
        assert!((bottom.len - 60.0).abs() < 0.01);
        assert!((bottom.top + bottom.len - 300.0).abs() < 0.01, "맨 아래 = 트랙 끝");
        assert!(top.top.abs() < 0.01, "맨 위");
        let mid = geometry(300.0, 20, 80, 40, 10.0).unwrap();
        assert!((mid.top - 120.0).abs() < 0.01);
    }

    #[test]
    fn min_thumb_is_kept() {
        let g = geometry(300.0, 20, 100_000, 0, 24.0).unwrap();
        assert!((g.len - 24.0).abs() < 0.01);
    }

    #[test]
    fn dragging_maps_back_to_the_offset() {
        let g = geometry(300.0, 20, 80, 40, 10.0).unwrap();
        assert_eq!(offset_for_top(&g, g.top, 80), 40);
        assert_eq!(offset_for_top(&g, 0.0, 80), 80);
        assert_eq!(offset_for_top(&g, 1000.0, 80), 0);
        assert_eq!(offset_for_top(&g, -50.0, 80), 80);
    }

    #[test]
    fn clicks_page_or_grab() {
        let g = geometry(300.0, 20, 80, 40, 10.0).unwrap();
        assert_eq!(hit(&g, 5.0), Hit::PageUp);
        assert_eq!(hit(&g, 299.0), Hit::PageDown);
        assert!(matches!(hit(&g, g.top + 5.0), Hit::Thumb { grab } if (grab - 5.0).abs() < 0.01));
    }
}
