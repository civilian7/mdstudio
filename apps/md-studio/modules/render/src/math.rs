//! LaTeX → RaTeX → SVG(글리프 경로) → PNG. 원본 `sc_ratex.dll` 의 `render` 와 같은 길.

use ratex_types::MathStyle;
use ratex_types::color::Color;

use crate::{MathOptions, Picture, RenderError, raster};

/// `\text{한글}` 처럼 KaTeX 글꼴에 없는 글자의 대체 글꼴.
/// ★ratex-unicode-font 는 `RATEX_UNICODE_FONT` 가 없으면 Windows 에서 중국어 글꼴을 집어 한글이 빈칸이 됐다(원본 실측).
/// 첫 조판 전에 맑은 고딕으로 정한다. 이미 누가 정했으면 그대로.
fn ensure_unicode_font() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if std::env::var_os("RATEX_UNICODE_FONT").is_some() {
            return;
        }
        #[cfg(windows)]
        {
            let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
            let malgun = format!("{windir}\\Fonts\\malgun.ttf");
            if std::path::Path::new(&malgun).exists() {
                // SAFETY: 첫 조판 전에 한 번(Once). 이 변수를 읽는 곳은 ratex-unicode-font 의 첫 사용뿐이다.
                unsafe { std::env::set_var("RATEX_UNICODE_FONT", malgun) };
            }
        }
    });
}

pub(crate) fn svg(tex: &str, opts: &MathOptions) -> Result<(String, f32, f32, f32), RenderError> {
    ensure_unicode_font();
    let ast = ratex_parser::parse(tex).map_err(|e| RenderError::Syntax(e.to_string()))?;
    let style = if opts.display { MathStyle::Display } else { MathStyle::Text };
    let [r, g, b] = opts.color;
    let color = Color::rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let layout_options = ratex_layout::LayoutOptions::default().with_style(style).with_color(color);
    let layout_box = ratex_layout::layout(&ast, &layout_options);
    let list = ratex_layout::to_display_list(&layout_box);
    let font = opts.font_px.clamp(6.0, 96.0) as f64;
    let pad = 1.0;
    let svg = ratex_svg::render_to_svg(
        &list,
        &ratex_svg::SvgOptions { font_size: font, padding: pad, stroke_width: font * 0.04, embed_glyphs: true, font_dir: String::new() },
    );
    // SVG 좌표는 em × font_size + padding. 베이스라인은 y = height(em).
    let w = (list.width * font + pad * 2.0) as f32;
    let h = ((list.height + list.depth) * font + pad * 2.0) as f32;
    let baseline = (list.height * font + pad) as f32;
    Ok((svg, w, h, baseline))
}

pub(crate) fn render(tex: &str, opts: &MathOptions) -> Result<Picture, RenderError> {
    let (svg, _, _, baseline) = svg(tex, opts)?;
    // 아주 긴 수식이 거대한 비트맵을 만들지 않게(원본 기본 8192×4096)
    let (png, w, h, fit) = raster::svg_to_png(&svg, opts.scale, (8192, 4096), None, false)?;
    Ok(Picture { png, width: w, height: h, baseline: Some(baseline * fit) })
}

