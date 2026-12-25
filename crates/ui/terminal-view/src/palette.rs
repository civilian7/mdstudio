//! 터미널 색 → 테마 색. ANSI 16색은 테마의 빨강·초록·노랑·파랑·자홍·청록에 맞추고(밝은 쪽은 한 단계 밝게/어둡게),
//! 검정·흰색은 바탕·글자색에서 만든다. 256색 표와 트루컬러는 xterm 표준 그대로다.

use gpui_kit::component::{ActiveTheme as _, Colorize as _};
use gpui_kit::{App, Hsla, Rgba};
use lumi_terminal::CellColor;

/// 지금 테마의 터미널 팔레트.
#[derive(Clone, Debug)]
pub struct Palette {
    pub fg: Hsla,
    pub bg: Hsla,
    pub cursor: Hsla,
    pub selection: Hsla,
    /// 찾기 일치 / 지금 고른 일치 바탕.
    pub find: Hsla,
    pub find_current: Hsla,
    ansi: [Hsla; 16],
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        let t = cx.theme();
        let dark = t.is_dark();
        let (fg, bg) = (t.foreground, t.background);
        // 밝은 쪽: 어두운 테마는 밝게, 밝은 테마는 어둡게(둘 다 바탕과 대비가 커지는 방향)
        let bright = |c: Hsla| if dark { c.lighten(0.12) } else { c.darken(0.08) };
        let (black, white) = if dark { (bg.mix(fg, 0.78), fg.mix(bg, 0.82)) } else { (fg, bg.mix(fg, 0.82)) };
        let ansi = [
            black,
            t.red,
            t.green,
            t.yellow,
            t.blue,
            t.magenta,
            t.cyan,
            white,
            t.muted_foreground,
            bright(t.red),
            bright(t.green),
            bright(t.yellow),
            bright(t.blue),
            bright(t.magenta),
            bright(t.cyan),
            if dark { fg } else { bg.mix(fg, 0.95) },
        ];
        Self { fg, bg, cursor: t.caret, selection: t.selection, find: t.yellow.opacity(0.4), find_current: t.yellow, ansi }
    }

    /// 시험용: 고정 팔레트.
    #[cfg(test)]
    pub fn fixed() -> Self {
        let gray = |l: f32| Hsla { h: 0.0, s: 0.0, l, a: 1.0 };
        let mut ansi = [gray(0.5); 16];
        for (i, a) in ansi.iter_mut().enumerate() {
            *a = Hsla { h: i as f32 / 16.0, s: 0.8, l: 0.5, a: 1.0 };
        }
        Self { fg: gray(0.9), bg: gray(0.1), cursor: gray(0.95), selection: gray(0.3), find: gray(0.5), find_current: gray(0.7), ansi }
    }

    pub fn resolve(&self, color: CellColor) -> Hsla {
        match color {
            CellColor::Fg => self.fg,
            CellColor::Bg => self.bg,
            CellColor::Ansi(i) => self.ansi[usize::from(i & 15)],
            CellColor::Indexed(i) => rgb_to_hsla(indexed_rgb(i)),
            CellColor::Rgb(r, g, b) => rgb_to_hsla((r, g, b)),
        }
    }
}

fn rgb_to_hsla((r, g, b): (u8, u8, u8)) -> Hsla {
    Rgba { r: f32::from(r) / 255.0, g: f32::from(g) / 255.0, b: f32::from(b) / 255.0, a: 1.0 }.into()
}

/// xterm 256색 표의 16~255번(색 큐브 216 + 회색 24). 0~15 는 테마 팔레트다.
pub fn indexed_rgb(i: u8) -> (u8, u8, u8) {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match i {
        16..=231 => {
            let n = i - 16;
            (LEVELS[usize::from(n / 36)], LEVELS[usize::from(n / 6 % 6)], LEVELS[usize::from(n % 6)])
        }
        232..=255 => {
            let v = 8 + 10 * (i - 232);
            (v, v, v)
        }
        _ => (0, 0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xterm_cube_and_grays() {
        assert_eq!(indexed_rgb(16), (0, 0, 0));
        assert_eq!(indexed_rgb(21), (0, 0, 255));
        assert_eq!(indexed_rgb(196), (255, 0, 0));
        assert_eq!(indexed_rgb(231), (255, 255, 255));
        assert_eq!(indexed_rgb(232), (8, 8, 8));
        assert_eq!(indexed_rgb(255), (238, 238, 238));
    }
}
