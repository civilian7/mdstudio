//! 표 → 그림(원본 sc-mdview 「표를 이미지로 복사」, `blockActions.ts` `elementToPng` 대응, docs/80 9절).
//!
//! 원본은 브라우저가 그린 표를 `foreignObject` 로 구웠다. 여기서는 표를 SVG(테두리·머리글 음영·굵게·열 정렬)로 다시 그려
//! resvg 로 굽는다. 글 폭은 부르는 쪽이 화면과 같은 글꼴로 재서 준다(`measure`) — 열 폭이 화면과 같게 잡힌다.
//! 칸 안 꾸밈(굵게·코드·링크 색)은 글만 옮긴다. 칸 글은 접지 않는다(줄바꿈 `\n` 만 줄로).

use crate::{Picture, RenderError, raster};

/// 열 정렬.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// 굽는 모양(원본 CSS: 칸 여백 4px 8px·줄 높이 1.6·머리글 음영·그림 둘레 12px).
#[derive(Clone, Debug)]
pub struct TableStyle {
    pub font_family: String,
    pub font_px: f32,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
    pub border: [u8; 3],
    pub head_bg: [u8; 3],
    /// PNG 배율(원본 최소 2).
    pub scale: f32,
}

impl Default for TableStyle {
    fn default() -> Self {
        Self {
            // 부르는 쪽이 테마 글꼴을 준다. 비우면 sans-serif(raster 가 맑은 고딕으로 잇는다)
            font_family: String::new(),
            font_px: 14.0,
            fg: [0x1a, 0x1a, 0x1a],
            bg: [0xff, 0xff, 0xff],
            border: [0xd0, 0xd0, 0xd0],
            head_bg: [0xf0, 0xf0, 0xf0],
            scale: 2.0,
        }
    }
}

const PAD_X: f32 = 8.0;
const PAD_Y: f32 = 4.0;
const MARGIN: f32 = 12.0;
const LINE: f32 = 1.6;
/// 그림 한 변 상한(원본 `MAX_SIDE`) — 넘으면 비율을 지켜 줄인다.
const MAX_SIDE: u32 = 8192;

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

/// 머리글 칸이 모두 비었나(원본 `dropEmptyTableHeads` — 빈 머리글 행은 그리지 않는다).
pub fn head_is_empty(headers: &[String]) -> bool {
    headers.iter().all(|h| h.trim().is_empty())
}

/// 표 SVG 와 (폭, 높이). `measure(글, 굵게)` = 한 줄 글 폭(px).
pub fn table_svg(
    headers: &[String],
    rows: &[Vec<String>],
    aligns: &[CellAlign],
    style: &TableStyle,
    measure: &dyn Fn(&str, bool) -> f32,
) -> (String, f32, f32) {
    let with_head = !head_is_empty(headers) || rows.is_empty();
    let mut table: Vec<(&[String], bool)> = Vec::with_capacity(rows.len() + 1);
    if with_head {
        table.push((headers, true));
    }
    table.extend(rows.iter().map(|r| (r.as_slice(), false)));
    let cols = table.iter().map(|(r, _)| r.len()).max().unwrap_or(0).max(1);
    let line_h = style.font_px * LINE;
    let mut col_w = vec![PAD_X * 2.0 + style.font_px; cols];
    let mut row_h = Vec::with_capacity(table.len());
    for (cells, head) in &table {
        let mut lines = 1usize;
        for (ix, cell) in cells.iter().enumerate() {
            let mut n = 0;
            for line in cell.split('\n') {
                n += 1;
                col_w[ix] = col_w[ix].max(measure(line.trim(), *head).ceil() + PAD_X * 2.0);
            }
            lines = lines.max(n);
        }
        row_h.push(lines as f32 * line_h + PAD_Y * 2.0);
    }
    let table_w: f32 = col_w.iter().sum();
    let table_h: f32 = row_h.iter().sum();
    let (w, h) = (table_w + MARGIN * 2.0, table_h + MARGIN * 2.0);
    let (fg, border) = (hex(style.fg), hex(style.border));
    let family = if style.font_family.is_empty() { "sans-serif" } else { style.font_family.as_str() };
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{}"/>"#,
        hex(style.bg)
    );
    let mut y = MARGIN;
    for (r, (cells, head)) in table.iter().enumerate() {
        if *head {
            s.push_str(&format!(r#"<rect x="{MARGIN}" y="{y}" width="{table_w}" height="{}" fill="{}"/>"#, row_h[r], hex(style.head_bg)));
        }
        let mut x = MARGIN;
        for (ix, &cw) in col_w.iter().enumerate() {
            let cell = cells.get(ix).map(String::as_str).unwrap_or("");
            let align = if *head && aligns.get(ix).is_none() { CellAlign::Left } else { aligns.get(ix).copied().unwrap_or_default() };
            let (tx, anchor) = match align {
                CellAlign::Left => (x + PAD_X, "start"),
                CellAlign::Center => (x + cw / 2.0, "middle"),
                CellAlign::Right => (x + cw - PAD_X, "end"),
            };
            for (i, line) in cell.split('\n').enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let cy = y + PAD_Y + line_h * (i as f32 + 0.5);
                s.push_str(&format!(
                    r#"<text x="{tx}" y="{cy}" text-anchor="{anchor}" dominant-baseline="central" font-family="{}" font-size="{}" font-weight="{}" fill="{fg}" xml:space="preserve">{}</text>"#,
                    esc(family),
                    style.font_px,
                    if *head { 600 } else { 400 },
                    esc(line)
                ));
            }
            x += cw;
        }
        y += row_h[r];
    }
    // 테두리: 칸마다 1px(원본 border-collapse)
    let mut lines = String::new();
    let mut x = MARGIN;
    for cw in std::iter::once(0.0).chain(col_w.iter().copied()) {
        x += cw;
        lines.push_str(&format!("M{x} {MARGIN}V{} ", MARGIN + table_h));
    }
    let mut y = MARGIN;
    for rh in std::iter::once(0.0).chain(row_h.iter().copied()) {
        y += rh;
        lines.push_str(&format!("M{MARGIN} {y}H{} ", MARGIN + table_w));
    }
    s.push_str(&format!(r#"<path d="{}" stroke="{border}" stroke-width="1" fill="none" shape-rendering="crispEdges"/></svg>"#, lines.trim_end()));
    (s, w, h)
}

/// 표 PNG(배경 = `style.bg`).
pub fn table_png(
    headers: &[String],
    rows: &[Vec<String>],
    aligns: &[CellAlign],
    style: &TableStyle,
    measure: &dyn Fn(&str, bool) -> f32,
) -> Result<Picture, RenderError> {
    if headers.is_empty() && rows.is_empty() {
        return Err(RenderError::Empty);
    }
    let (svg, _, _) = table_svg(headers, rows, aligns, style, measure);
    let scale = style.scale.max(1.0);
    let max = ((MAX_SIDE as f32 / scale) as u32, (MAX_SIDE as f32 / scale) as u32);
    let [r, g, b] = style.bg;
    let (png, width, height, _) = raster::svg_to_png(&svg, scale, max, Some([r, g, b, 255]), true)?;
    Ok(Picture { png, width, height, baseline: None })
}

/// GFM 구분 행(`| :-- | --: |`)에서 열 정렬을 읽는다. 표 마크다운의 둘째 줄.
pub fn aligns_from_markdown(markdown: &str) -> Vec<CellAlign> {
    let Some(sep) = markdown.lines().nth(1) else { return Vec::new() };
    let sep = sep.trim().trim_start_matches('|').trim_end_matches('|');
    sep.split('|')
        .map(|c| {
            let c = c.trim();
            match (c.starts_with(':'), c.ends_with(':') && c.len() > 1) {
                (true, true) => CellAlign::Center,
                (false, true) => CellAlign::Right,
                _ => CellAlign::Left,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn aligns_from_delimiter_row() {
        let md = "| a | b | c | d |\n| :-- | :-: | --: | --- |\n| 1 | 2 | 3 | 4 |";
        assert_eq!(aligns_from_markdown(md), vec![CellAlign::Left, CellAlign::Center, CellAlign::Right, CellAlign::Left]);
        assert!(aligns_from_markdown("| a |").is_empty());
    }

    #[test]
    fn svg_lays_out_columns_from_measure_and_escapes() {
        let measure = |t: &str, bold: bool| t.chars().count() as f32 * if bold { 10.0 } else { 8.0 };
        let (svg, w, h) = table_svg(
            &s(&["이름", "값"]),
            &[s(&["a<b", "1"]), s(&["긴 글자 칸", "2\n3"])],
            &[CellAlign::Left, CellAlign::Right],
            &TableStyle::default(),
            &measure,
        );
        // 열 폭 = 가장 넓은 칸 + 여백 16, 둘레 12
        let c0 = (6.0 * 8.0f32).max(20.0 + 14.0) + 16.0;
        assert!((w - (c0 + (8.0f32 + 16.0).max(30.0) + 24.0)).abs() < 0.01, "{w}");
        // 세 행: 머리 1줄·1줄·2줄
        let lh = 14.0 * 1.6;
        assert!((h - (lh * 4.0 + 8.0 * 3.0 + 24.0)).abs() < 0.01, "{h}");
        assert!(svg.contains("a&lt;b") && svg.contains(r#"text-anchor="end""#) && svg.contains(r#"font-weight="600""#));
    }

    #[test]
    fn empty_head_row_is_dropped_and_png_bakes() {
        let measure = |t: &str, _: bool| t.len() as f32 * 7.0;
        let (svg, _, _) = table_svg(&s(&["", ""]), &[s(&["x", "y"])], &[], &TableStyle::default(), &measure);
        assert!(!svg.contains("#f0f0f0"), "빈 머리글 행은 음영이 없다");
        let pic = table_png(&s(&["A", "B"]), &[s(&["1", "2"])], &[], &TableStyle::default(), &measure).unwrap();
        assert!(pic.png.starts_with(&[0x89, b'P', b'N', b'G']) && pic.width > 24.0);
        assert_eq!(table_png(&[], &[], &[], &TableStyle::default(), &measure).unwrap_err(), RenderError::Empty);
    }
}
