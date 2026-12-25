//! 미리보기 표 「이미지로 복사」(docs/80 9절, 원본 sc-mdview `blockActions.ts` 「표를 이미지로 복사」).
//!
//! 원본은 브라우저가 그린 표를 그대로 구웠다. 여기서는 표를 화면과 같은 글꼴로 재서 SVG 로 다시 그리고 resvg 로 구워
//! (`md_studio_render::table`) 클립보드에 PNG 로 담는다. 색은 지금 테마, 칸 여백·머리글 음영·굵기·열 정렬·빈 머리글 빼기는
//! 미리보기 표와 같다. 칸 안 꾸밈(굵게·코드·링크 색)은 글만 옮긴다.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::text::TableData;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_render::table::{self as table_img, TableStyle};

fn rgb(c: Hsla) -> [u8; 3] {
    let c = c.to_rgb();
    [(c.r * 255.).round() as u8, (c.g * 255.).round() as u8, (c.b * 255.).round() as u8]
}

/// `fg` 를 `bg` 위에 `a` 만큼 섞은 색(원본 머리글 음영 = 글자색 6%).
pub(crate) fn mix(fg: [u8; 3], bg: [u8; 3], a: f32) -> [u8; 3] {
    let m = |f: u8, b: u8| (f as f32 * a + b as f32 * (1. - a)).round() as u8;
    [m(fg[0], bg[0]), m(fg[1], bg[1]), m(fg[2], bg[2])]
}

/// 지금 테마·글꼴로 표 PNG 를 굽는다.
pub(crate) fn table_png(table: &TableData, window: &mut Window, cx: &App) -> Result<Vec<u8>, String> {
    let theme = cx.theme();
    let (fg, bg) = (rgb(theme.foreground), rgb(theme.background));
    let font_px = f32::from(theme.font_size);
    let family = theme.font_family.clone();
    let style = TableStyle {
        font_family: family.to_string(),
        font_px,
        fg,
        bg,
        border: rgb(theme.border),
        head_bg: mix(fg, bg, 0.06),
        scale: window.scale_factor().max(2.),
    };
    let base = window.text_style();
    let text_system = window.text_system().clone();
    let measure = |s: &str, bold: bool| {
        if s.is_empty() {
            return 0.;
        }
        let mut ts = base.clone();
        ts.font_family = family.clone();
        ts.font_weight = if bold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
        let run = ts.to_run(s.len());
        f32::from(text_system.layout_line(s, px(font_px), &[run], None).width)
    };
    let aligns = table_img::aligns_from_markdown(&table.markdown);
    table_img::table_png(&table.headers, &table.rows, &aligns, &style, &measure).map(|p| p.png).map_err(|e| e.to_string())
}

/// 탭으로 나눈 글(엑셀 붙여넣기). 칸에 줄바꿈(`<br>`)·탭·큰따옴표가 있으면 엑셀처럼 큰따옴표로 감싼다 — 감싸지 않으면 행이 갈라진다.
pub(crate) fn tsv(table: &TableData) -> String {
    let cell = |c: &String| {
        if c.contains(['\n', '\t', '"']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() }
    };
    std::iter::once(&table.headers)
        .chain(table.rows.iter())
        .map(|r| r.iter().map(cell).collect::<Vec<_>>().join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 이미지로 복사할 수 있는 표 크기 상한: 행(머리글 포함)과 칸 수. 넘으면 굽지 않고 못 한다고 알린다.
pub(crate) const IMAGE_MAX_ROWS: usize = 200;
pub(crate) const IMAGE_MAX_CELLS: usize = 2000;

/// 이미지로 만들기에 너무 큰 표인가(행 수 또는 칸 수).
pub(crate) fn too_big_for_image(table: &TableData) -> bool {
    let rows = table.rows.len() + 1;
    let cols = table.headers.len().max(table.rows.iter().map(Vec::len).max().unwrap_or(0));
    rows > IMAGE_MAX_ROWS || rows * cols > IMAGE_MAX_CELLS
}

/// 표를 PNG 로 구워 클립보드에 담고 결과를 알림으로 알린다. 너무 큰 표는 굽지 않는다.
pub(crate) fn copy_table_image(data: &TableData, window: &mut Window, cx: &mut App) {
    if too_big_for_image(data) {
        window.push_notification(Notification::warning(t!("prv.table.image_too_big", rows = IMAGE_MAX_ROWS, cells = IMAGE_MAX_CELLS)), cx);
        return;
    }
    match table_png(data, window, cx) {
        Ok(png) => {
            cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png)));
            window.push_notification(Notification::info(t!("prv.table.image_done")), cx);
        }
        Err(_) => window.push_notification(Notification::warning(t!("prv.table.image_failed")), cx),
    }
}

/// 표 도구 줄의 「이미지로 복사」 단추(아이콘만, 이름은 툴팁).
pub(crate) fn copy_image_button(table: &TableData, start: usize, cx: &App) -> Button {
    let data = table.clone();
    lumi_shell::chrome::icon_chip(("lumi-table-image", start), Lucide::Image, lumi_theme::layout::IconSize::Medium, cx).tooltip(t!("prv.table.image")).on_click(move |_, window, cx| {
        copy_table_image(&data, window, cx);
    })
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn head_shade_is_six_percent_of_text() {
        assert_eq!(mix([0, 0, 0], [255, 255, 255], 0.06), [240, 240, 240]);
        assert_eq!(mix([255, 255, 255], [0, 0, 0], 0.06), [15, 15, 15]);
    }

    #[test]
    fn big_tables_are_refused_for_image_copy() {
        let mk = |rows: usize, cols: usize| TableData {
            headers: vec!["h".into(); cols],
            rows: vec![vec!["x".into(); cols]; rows],
            ..Default::default()
        };
        assert!(!too_big_for_image(&mk(50, 5)));
        assert!(!too_big_for_image(&mk(IMAGE_MAX_ROWS - 1, 2)), "행 상한 안");
        assert!(too_big_for_image(&mk(IMAGE_MAX_ROWS, 2)), "머리글 포함 행 상한 초과");
        assert!(too_big_for_image(&mk(150, 20)), "칸 수 상한 초과");
    }

    #[test]
    fn tsv_quotes_cells_with_breaks() {
        let t = TableData {
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1\n2".into(), "say \"hi\"".into()], vec!["x".into(), "y".into()]],
            ..Default::default()
        };
        assert_eq!(tsv(&t), "a\tb\n\"1\n2\"\t\"say \"\"hi\"\"\"\nx\ty");
    }
}
