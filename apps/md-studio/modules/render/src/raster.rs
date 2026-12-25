//! SVG 글 → PNG(resvg). 시스템 글꼴은 처음 한 번 읽어 둔다(그래프 글자용).

use std::sync::{Arc, OnceLock};

use resvg::{tiny_skia, usvg};

use crate::RenderError;

fn fonts() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        // 한글이 빠지지 않게 sans-serif 를 맑은 고딕으로(있으면)
        if db.faces().any(|f| f.families.iter().any(|(n, _)| n == "Malgun Gothic")) {
            db.set_sans_serif_family("Malgun Gothic");
            db.set_serif_family("Malgun Gothic");
        }
        Arc::new(db)
    })
    .clone()
}

/// usvg 옵션: `<image href>` 는 `data:` 만 푼다(docs/93 — usvg 기본은 파일 이름 href 를 디스크·UNC 에서 읽는다.
/// 문서의 DOT·mermaid·수식에서 온 SVG 가 로컬 파일을 그리거나 SMB 에 접속하지 않게. 포크 gpui `svg_renderer` 와 같은 규칙).
pub(crate) fn options() -> usvg::Options<'static> {
    usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    }
}

/// SVG → (PNG, 논리 폭, 논리 높이, 실제로 쓴 축소 비율). `max` 를 넘으면 비율을 지켜 줄인다.
/// `background` 가 있으면 그 색으로 먼저 칠한다.
pub(crate) fn svg_to_png(
    svg: &str,
    scale: f32,
    max: (u32, u32),
    background: Option<[u8; 4]>,
    with_fonts: bool,
) -> Result<(Vec<u8>, f32, f32, f32), RenderError> {
    let mut opt = options();
    if with_fonts {
        opt.fontdb = fonts();
    }
    let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| RenderError::Failed(format!("svg: {e}")))?;
    let size = tree.size();
    let fit = (max.0 as f32 / size.width().max(1.0)).min(max.1 as f32 / size.height().max(1.0)).min(1.0);
    let logical_w = size.width() * fit;
    let logical_h = size.height() * fit;
    let s = scale.clamp(1.0, 4.0) * fit;
    let w = (size.width() * s).ceil().max(1.0) as u32;
    let h = (size.height() * s).ceil().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or_else(|| RenderError::Failed("pixmap".into()))?;
    if let Some([r, g, b, a]) = background {
        pixmap.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
    }
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pixmap.as_mut());
    let png = pixmap.encode_png().map_err(|e| RenderError::Failed(format!("png: {e}")))?;
    Ok((png, logical_w, logical_h, fit))
}

/// (9차 G) SVG → 경로 목록(절대 좌표, SVG 단위) — 내보내기 PDF 가 수식을 **벡터**로 그리게. 글리프가 경로인 SVG(RaTeX
/// `embed_glyphs`)만 온전하다(글자 노드·그림 노드는 버린다). 단색 채우기·선만 옮긴다(그라디언트는 RaTeX 가 내지 않는다).
pub(crate) fn svg_paths(svg: &str) -> Result<(Vec<crate::VectorPath>, f32, f32), RenderError> {
    let tree = usvg::Tree::from_str(svg, &options()).map_err(|e| RenderError::Failed(format!("svg: {e}")))?;
    let mut out = Vec::new();
    collect(tree.root(), &mut out);
    let size = tree.size();
    Ok((out, size.width(), size.height()))
}

fn color_of(p: &usvg::Paint) -> Option<[u8; 3]> {
    match p {
        usvg::Paint::Color(c) => Some([c.red, c.green, c.blue]),
        _ => None,
    }
}

fn collect(g: &usvg::Group, out: &mut Vec<crate::VectorPath>) {
    use crate::PathCmd;
    for n in g.children() {
        match n {
            usvg::Node::Group(g) => collect(g, out),
            usvg::Node::Path(p) if p.is_visible() => {
                let Some(data) = p.data().clone().transform(p.abs_transform()) else { continue };
                let mut cmds = Vec::new();
                for seg in data.segments() {
                    use tiny_skia::PathSegment as S;
                    cmds.push(match seg {
                        S::MoveTo(a) => PathCmd::Move(a.x, a.y),
                        S::LineTo(a) => PathCmd::Line(a.x, a.y),
                        S::QuadTo(a, b) => PathCmd::Quad(a.x, a.y, b.x, b.y),
                        S::CubicTo(a, b, c) => PathCmd::Cubic(a.x, a.y, b.x, b.y, c.x, c.y),
                        S::Close => PathCmd::Close,
                    });
                }
                let fill = p.fill().and_then(|f| color_of(f.paint()).map(|c| (c, f.rule() == usvg::FillRule::EvenOdd)));
                let stroke = p.stroke().and_then(|s| color_of(s.paint()).map(|c| (c, s.width().get())));
                if !cmds.is_empty() && (fill.is_some() || stroke.is_some()) {
                    out.push(crate::VectorPath { cmds, fill: fill.map(|f| f.0), even_odd: fill.is_some_and(|f| f.1), stroke });
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images(g: &usvg::Group) -> usize {
        g.children()
            .iter()
            .map(|n| match n {
                usvg::Node::Group(g) => images(g),
                usvg::Node::Image(_) => 1,
                _ => 0,
            })
            .sum()
    }

    /// docs/93: SVG 의 `<image href>` 는 data URL 만 풀고 파일 경로(절대·UNC)는 읽지 않는다.
    #[test]
    fn image_href_reads_data_urls_but_not_files() {
        use base64::Engine as _;
        let png = tiny_skia::Pixmap::new(2, 2).unwrap().encode_png().unwrap();
        let path = std::env::temp_dir().join(format!("mdstudio-raster-href-{}.png", std::process::id()));
        std::fs::write(&path, &png).unwrap();
        let svg = |href: &str| {
            format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><image href=\"{href}\" width=\"10\" height=\"10\"/></svg>")
        };
        let file = svg(&path.to_string_lossy());
        // 기본 옵션은 파일을 읽는다(이 시험이 뜻 있는지 확인)
        assert_eq!(images(usvg::Tree::from_str(&file, &usvg::Options::default()).unwrap().root()), 1);
        assert_eq!(images(usvg::Tree::from_str(&file, &options()).unwrap().root()), 0);
        let data = svg(&format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png)));
        assert_eq!(images(usvg::Tree::from_str(&data, &options()).unwrap().root()), 1);
        // 굽기·경로 뽑기 길도 같은 옵션
        assert!(svg_to_png(&file, 1.0, (100, 100), None, false).is_ok());
        assert!(svg_paths(&file).is_ok());
        let _ = std::fs::remove_file(&path);
    }
}
