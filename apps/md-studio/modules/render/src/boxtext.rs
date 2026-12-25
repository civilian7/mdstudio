//! 괘선 표(`boxtable-image`, 원본 `boxtable.ts`) → 그림. 글을 **그대로** 고정폭 칸에 놓아 PNG 로 굽는다.
//!
//! 글자마다 칸 좌표를 따로 준다(`<text x="x1 x2 …">`) — 글꼴이 달라도 괘선이 어긋나지 않는다. 칸 폭은 반각 = `font_px × 0.6`,
//! 전각(한글·한자)은 두 칸. 괘선 문자 같은 모호폭 글자는 한 칸(원본 `fitAmbiguousWide` 의 가로 눌러 넣기는 하지 않는다).

use unicode_width::UnicodeWidthChar as _;

use crate::{Picture, RenderError, raster};

/// 굽는 모양.
#[derive(Clone, Debug)]
pub struct BoxTextStyle {
    pub font_family: String,
    pub font_px: f32,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
    /// PNG 배율.
    pub scale: f32,
}

const MARGIN: f32 = 12.0;
const CELL: f32 = 0.6;
const LINE: f32 = 1.0;
const MAX_SIDE: u32 = 8192;
/// 이보다 크면 굽지 않는다(글 한 덩이가 그림 수천 장 크기가 되지 않게).
pub const MAX_LINES: usize = 400;
pub const MAX_COLS: usize = 400;

fn esc(c: char, out: &mut String) {
    match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        c if (c as u32) < 0x20 => {}
        c => out.push(c),
    }
}

/// 글의 (칸 수 폭, 줄 수). 탭은 네 칸 맞춤으로 풀지 않고 공백 한 칸 폭으로 센다(괘선 표에 탭을 쓰지 않는다).
fn cols_of(line: &str) -> usize {
    line.chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// 괘선 글 → SVG 와 (폭, 높이).
pub fn svg(text: &str, style: &BoxTextStyle) -> (String, f32, f32) {
    let lines: Vec<&str> = text.trim_end_matches(['\n', '\r']).split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let cell = style.font_px * CELL;
    let line_h = style.font_px * (1.0 + LINE * 0.3).max(1.0);
    let cols = lines.iter().map(|l| cols_of(l)).max().unwrap_or(0);
    let (w, h) = (cols as f32 * cell + MARGIN * 2.0, lines.len() as f32 * line_h + MARGIN * 2.0);
    let family = if style.font_family.is_empty() { "monospace" } else { style.font_family.as_str() };
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{}"/>"#,
        hex(style.bg)
    );
    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let y = MARGIN + line_h * (i as f32 + 0.5);
        let mut xs = String::new();
        let mut body = String::new();
        let mut col = 0usize;
        for c in line.chars() {
            let cw = c.width().unwrap_or(0);
            if cw == 0 {
                continue;
            }
            // 전각은 두 칸의 한가운데가 아니라 왼쪽 끝에 놓는다(글자 폭이 두 칸)
            xs.push_str(&format!("{} ", MARGIN + col as f32 * cell));
            esc(c, &mut body);
            col += cw;
        }
        s.push_str(&format!(
            r#"<text x="{}" y="{y}" dominant-baseline="central" font-family="{}" font-size="{}" fill="{}" xml:space="preserve">{body}</text>"#,
            xs.trim_end(),
            family.replace('"', ""),
            style.font_px,
            hex(style.fg),
        ));
    }
    s.push_str("</svg>");
    (s, w, h)
}

/// 괘선 글 PNG(배경 = `style.bg`). 너무 크면 [`RenderError::Failed`].
pub fn png(text: &str, style: &BoxTextStyle) -> Result<Picture, RenderError> {
    if text.trim().is_empty() {
        return Err(RenderError::Empty);
    }
    let n = text.lines().count();
    let cols = text.lines().map(cols_of).max().unwrap_or(0);
    if n > MAX_LINES || cols > MAX_COLS {
        return Err(RenderError::Failed(format!("too large ({n} lines, {cols} columns)")));
    }
    let (svg, _, _) = svg(text, style);
    let scale = style.scale.max(1.0);
    let max = ((MAX_SIDE as f32 / scale) as u32, (MAX_SIDE as f32 / scale) as u32);
    let [r, g, b] = style.bg;
    let (png, width, height, _) = raster::svg_to_png(&svg, scale, max, Some([r, g, b, 255]), true)?;
    Ok(Picture { png, width, height, baseline: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> BoxTextStyle {
        BoxTextStyle { font_family: String::new(), font_px: 14.0, fg: [0, 0, 0], bg: [255, 255, 255], scale: 2.0 }
    }

    const TABLE: &str = "┌────┬────┐\n│ 이름 │ 값 │\n├────┼────┤\n│ a  │ 1  │\n└────┴────┘\n";

    #[test]
    fn wide_chars_take_two_cells_and_size_follows_the_widest_line() {
        let (svg, w, h) = svg(TABLE, &style());
        assert_eq!(cols_of("│ 이름 │ 값 │"), 13, "한글은 두 칸");
        assert!((w - (13. * 14. * 0.6 + 24.)).abs() < 0.01, "{w}");
        assert!(h > 24.0 + 5.0 * 14.0 - 0.01, "{h}");
        assert!(svg.contains("<text x=\"12 "), "{svg}");
        assert!(svg.contains("xml:space=\"preserve\""));
    }

    #[test]
    fn png_is_made_and_big_or_empty_text_is_refused() {
        let p = png(TABLE, &style()).unwrap();
        assert_eq!(&p.png[..4], &[0x89, b'P', b'N', b'G']);
        assert!(p.width > 100.0 && p.height > 60.0);
        assert!(matches!(png("  \n", &style()), Err(RenderError::Empty)));
        assert!(matches!(png(&"x\n".repeat(MAX_LINES + 1), &style()), Err(RenderError::Failed(_))));
    }
}
