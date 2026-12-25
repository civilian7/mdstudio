//! MDStudio 미리보기 그림 굽기(툴킷 독립).
//!
//! 원본 LumiMD 는 수식을 `SCRaTeX`(sc_ratex.dll = RaTeX), mermaid 를 `SCMermaid`(sc_mermaid.dll = merman)로
//! **브라우저 없이** 그림으로 구웠다. 같은 Rust 엔진을 DLL 없이 바로 쓴다.
//!
//! - 수식: RaTeX(KaTeX 호환 조판, MIT. KaTeX 글꼴은 OFL-1.1 로 실행 파일에 실린다) → SVG(글리프가 경로) → resvg PNG.
//! - mermaid: merman(MIT OR Apache-2.0) → resvg-safe SVG → PNG. 원본과 달리 ELK 배치(EPL-2.0)는 넣지 않는다
//!   (`layout: elk` 를 요청한 다이어그램은 오류로 보인다).
//! - graphviz DOT: layout-rs(MIT) 부분 집합 → SVG → resvg PNG(시스템 글꼴). 원본에는 없던 것.
//!
//! 모두 동기 함수다. 부르는 쪽(앱)이 배경 스레드에서 부르고 결과를 캐시한다. 패닉은 잡아 오류로 바꾼다.

use std::hash::{Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[cfg(feature = "graphviz")]
mod dot;
#[cfg(feature = "math")]
mod math;
#[cfg(feature = "mermaid")]
mod mermaid;
mod raster;
pub mod boxtext;
pub mod table;

/// 구운 그림 한 장.
#[derive(Clone, Debug)]
pub struct Picture {
    /// PNG 바이트.
    pub png: Vec<u8>,
    /// 논리 크기(96DPI 픽셀) — 화면에 놓일 크기. PNG 픽셀은 이것 × 배율이다.
    pub width: f32,
    pub height: f32,
    /// 그림 위쪽에서 베이스라인까지(논리 픽셀). 문장 속 수식만 쓴다.
    pub baseline: Option<f32>,
}

/// 굽지 못한 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// 원문이 비었다.
    Empty,
    /// 문법·조판 오류(엔진이 낸 문구).
    Syntax(String),
    /// 이 빌드에 그 엔진이 없다(기능을 끄고 빌드).
    Unavailable(&'static str),
    /// 그 밖의 실패(래스터화·엔진 패닉 등).
    Failed(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::Empty => f.write_str("empty"),
            RenderError::Syntax(m) | RenderError::Failed(m) => f.write_str(m),
            RenderError::Unavailable(what) => write!(f, "{what} engine unavailable"),
        }
    }
}

/// 수식 굽기 옵션.
#[derive(Clone, Debug)]
pub struct MathOptions {
    /// 1em 크기(논리 픽셀). 본문 글자 크기를 준다.
    pub font_px: f32,
    /// 블록 수식(`$$`)이면 참 — 분수·적분이 크게 놓인다.
    pub display: bool,
    /// 글자색 RGB.
    pub color: [u8; 3],
    /// 굽는 배율(화면 배율). 1~4.
    pub scale: f32,
}

impl Default for MathOptions {
    fn default() -> Self {
        Self { font_px: 16.0, display: true, color: [0x20, 0x20, 0x20], scale: 2.0 }
    }
}

/// 다이어그램 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagramKind {
    Mermaid,
    Graphviz,
}

/// 코드 블록 언어 → 다이어그램 종류(대소문자 무시). 원본 미리보기 규칙: ```mermaid. `dot`·`graphviz`·`gv` 는 여기서 더했다.
pub fn diagram_kind(lang: &str) -> Option<DiagramKind> {
    let lang = lang.trim().split(|c: char| c.is_whitespace() || c == '{').next().unwrap_or("");
    match lang.to_ascii_lowercase().as_str() {
        "mermaid" | "mmd" => Some(DiagramKind::Mermaid),
        "dot" | "graphviz" | "gv" => Some(DiagramKind::Graphviz),
        _ => None,
    }
}

/// 다이어그램 굽기 옵션.
#[derive(Clone, Debug)]
pub struct DiagramOptions {
    /// 어두운 테마(mermaid `theme: dark`).
    pub dark: bool,
    /// 굽는 배율(1~4).
    pub scale: f32,
    /// 최대 논리 크기 — 넘으면 비율을 지켜 줄인다.
    pub max_width: u32,
    pub max_height: u32,
}

impl Default for DiagramOptions {
    fn default() -> Self {
        Self { dark: false, scale: 2.0, max_width: 2048, max_height: 4096 }
    }
}

/// 캐시 열쇠: 같은 원문·옵션이면 같은 값.
pub fn cache_key(kind: &str, source: &str, opts: &[u64]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut h);
    source.hash(&mut h);
    opts.hash(&mut h);
    h.finish()
}

fn guard<T>(f: impl FnOnce() -> Result<T, RenderError>) -> Result<T, RenderError> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => {
            let msg = p
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into());
            Err(RenderError::Failed(msg))
        }
    }
}

/// LaTeX 수식 하나(달러 기호를 뺀 알맹이)를 PNG 로 굽는다.
pub fn math_png(tex: &str, opts: &MathOptions) -> Result<Picture, RenderError> {
    if tex.trim().is_empty() {
        return Err(RenderError::Empty);
    }
    #[cfg(feature = "math")]
    {
        guard(|| math::render(tex, opts))
    }
    #[cfg(not(feature = "math"))]
    {
        let _ = opts;
        Err(RenderError::Unavailable("math"))
    }
}

/// 수식 하나를 SVG 글로(내보내기·시험용). 크기는 논리 픽셀.
pub fn math_svg(tex: &str, opts: &MathOptions) -> Result<(String, f32, f32, f32), RenderError> {
    if tex.trim().is_empty() {
        return Err(RenderError::Empty);
    }
    #[cfg(feature = "math")]
    {
        guard(|| math::svg(tex, opts))
    }
    #[cfg(not(feature = "math"))]
    {
        let _ = opts;
        Err(RenderError::Unavailable("math"))
    }
}

/// 벡터 경로 명령 하나(절대 좌표, 논리 픽셀).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCmd {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// 경로 하나와 칠(단색).
#[derive(Clone, Debug, PartialEq)]
pub struct VectorPath {
    pub cmds: Vec<PathCmd>,
    pub fill: Option<[u8; 3]>,
    /// 채우기 규칙이 짝홀(아니면 0 아님).
    pub even_odd: bool,
    /// 선 색·굵기.
    pub stroke: Option<([u8; 3], f32)>,
}

/// 벡터로 조판한 수식(9차 G 내보내기 — PDF 에 그림 대신 경로로 넣는다).
#[derive(Clone, Debug, PartialEq)]
pub struct MathVector {
    /// 논리 크기(픽셀).
    pub width: f32,
    pub height: f32,
    /// 위쪽에서 베이스라인까지(논리 픽셀).
    pub baseline: f32,
    pub paths: Vec<VectorPath>,
}

/// 수식 하나를 벡터 경로로(원본 `MdRenderMathPng` 의 그림 대신 — 종이에 찍어도 흐려지지 않는다).
pub fn math_vector(tex: &str, opts: &MathOptions) -> Result<MathVector, RenderError> {
    let (svg, w, h, baseline) = math_svg(tex, opts)?;
    let (paths, sw, sh) = guard(|| raster::svg_paths(&svg))?;
    // SVG 단위와 논리 크기가 다르면 맞춘다(지금은 같다)
    let (kx, ky) = (if sw > 0. { w / sw } else { 1. }, if sh > 0. { h / sh } else { 1. });
    let paths = if (kx - 1.).abs() < 1e-4 && (ky - 1.).abs() < 1e-4 {
        paths
    } else {
        paths
            .into_iter()
            .map(|mut p| {
                for c in &mut p.cmds {
                    *c = match *c {
                        PathCmd::Move(x, y) => PathCmd::Move(x * kx, y * ky),
                        PathCmd::Line(x, y) => PathCmd::Line(x * kx, y * ky),
                        PathCmd::Quad(a, b, x, y) => PathCmd::Quad(a * kx, b * ky, x * kx, y * ky),
                        PathCmd::Cubic(a, b, c2, d, x, y) => PathCmd::Cubic(a * kx, b * ky, c2 * kx, d * ky, x * kx, y * ky),
                        PathCmd::Close => PathCmd::Close,
                    };
                }
                p
            })
            .collect()
    };
    Ok(MathVector { width: w, height: h, baseline, paths })
}

/// 다이어그램 원문을 PNG 로 굽는다.
pub fn diagram_png(kind: DiagramKind, source: &str, opts: &DiagramOptions) -> Result<Picture, RenderError> {
    if source.trim().is_empty() {
        return Err(RenderError::Empty);
    }
    match kind {
        DiagramKind::Mermaid => {
            #[cfg(feature = "mermaid")]
            {
                guard(|| mermaid::render(source, opts))
            }
            #[cfg(not(feature = "mermaid"))]
            {
                Err(RenderError::Unavailable("mermaid"))
            }
        }
        DiagramKind::Graphviz => {
            #[cfg(feature = "graphviz")]
            {
                guard(|| dot::render(source, opts))
            }
            #[cfg(not(feature = "graphviz"))]
            {
                Err(RenderError::Unavailable("graphviz"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_size(p: &[u8]) -> (u32, u32) {
        assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
        let w = u32::from_be_bytes(p[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(p[20..24].try_into().unwrap());
        (w, h)
    }

    /// (9차 G) 벡터 수식: 경로가 있고 그림 안, 크기는 SVG 와 같다.
    #[cfg(feature = "math")]
    #[test]
    fn math_vector_has_paths_inside_the_box() {
        let opts = MathOptions { font_px: 14.0, display: true, color: [0x10, 0x20, 0x30], scale: 1.0 };
        let v = math_vector("\\frac{a}{b} + \\sqrt{x}", &opts).unwrap();
        let (_, w, h, base) = math_svg("\\frac{a}{b} + \\sqrt{x}", &opts).unwrap();
        assert_eq!((v.width, v.height, v.baseline), (w, h, base));
        assert!(v.paths.len() >= 3, "글리프마다 경로: {}", v.paths.len());
        assert!(v.paths.iter().any(|p| p.fill == Some([0x10, 0x20, 0x30])), "글자색");
        for p in &v.paths {
            for c in &p.cmds {
                if let PathCmd::Move(x, y) | PathCmd::Line(x, y) = *c {
                    assert!((-1.0..=w + 1.0).contains(&x) && (-1.0..=h + 1.0).contains(&y), "{x},{y} in {w}x{h}");
                }
            }
        }
        assert!(math_vector("\\frac{", &opts).is_err());
    }

    #[test]
    fn kinds_from_fence_language() {
        assert_eq!(diagram_kind("mermaid"), Some(DiagramKind::Mermaid));
        assert_eq!(diagram_kind("Mermaid {.x}"), Some(DiagramKind::Mermaid));
        assert_eq!(diagram_kind("dot"), Some(DiagramKind::Graphviz));
        assert_eq!(diagram_kind("graphviz"), Some(DiagramKind::Graphviz));
        assert_eq!(diagram_kind("rust"), None);
    }

    #[test]
    fn empty_sources_are_errors() {
        assert_eq!(math_png("  ", &MathOptions::default()).unwrap_err(), RenderError::Empty);
        assert_eq!(diagram_png(DiagramKind::Mermaid, "\n", &DiagramOptions::default()).unwrap_err(), RenderError::Empty);
    }

    #[cfg(feature = "math")]
    #[test]
    fn math_renders_with_baseline() {
        let p = math_png(r"\frac{a}{b} + \sqrt{x^2}", &MathOptions { display: false, ..Default::default() }).unwrap();
        let (w, h) = png_size(&p.png);
        assert!(w > 20 && h > 10, "{w}x{h}");
        assert!(p.width > 10.0 && p.height > 5.0);
        let b = p.baseline.unwrap();
        assert!(b > 0.0 && b <= p.height + 0.5, "{b} / {}", p.height);
        // 배율 2 → PNG 픽셀은 논리 크기의 약 두 배
        assert!((w as f32 - p.width * 2.0).abs() <= 2.0);
    }

    #[cfg(feature = "math")]
    #[test]
    fn display_math_is_taller_than_inline() {
        let t = r"\sum_{i=1}^{n} i";
        let a = math_png(t, &MathOptions { display: true, ..Default::default() }).unwrap();
        let b = math_png(t, &MathOptions { display: false, ..Default::default() }).unwrap();
        assert!(a.height > b.height);
    }

    #[cfg(feature = "math")]
    #[test]
    fn math_syntax_error_is_reported() {
        match math_png(r"\frac{a}{", &MathOptions::default()) {
            Err(RenderError::Syntax(m)) => assert!(!m.is_empty()),
            other => panic!("{other:?}"),
        }
    }

    #[cfg(feature = "math")]
    #[test]
    fn math_svg_has_paths() {
        let (svg, w, h, _) = math_svg("E=mc^2", &MathOptions::default()).unwrap();
        assert!(svg.starts_with("<svg") || svg.contains("<svg"));
        assert!(w > 0.0 && h > 0.0);
    }

    #[cfg(feature = "graphviz")]
    #[test]
    fn dot_renders() {
        let p = diagram_png(DiagramKind::Graphviz, "digraph { a -> b [label=\"x\"]; b -> c; }", &DiagramOptions::default()).unwrap();
        let (w, h) = png_size(&p.png);
        assert!(w > 20 && h > 40, "{w}x{h}");
    }

    #[cfg(feature = "graphviz")]
    #[test]
    fn dot_syntax_error_is_reported() {
        assert!(matches!(diagram_png(DiagramKind::Graphviz, "digraph { a -> ", &DiagramOptions::default()), Err(RenderError::Syntax(_))));
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn mermaid_renders_flowchart_and_respects_max() {
        let p = diagram_png(
            DiagramKind::Mermaid,
            "flowchart LR\n  A[시작] --> B{조건}\n  B -->|예| C[끝]\n",
            &DiagramOptions { max_width: 300, ..Default::default() },
        )
        .unwrap();
        let (w, _) = png_size(&p.png);
        assert!(w > 20);
        assert!(p.width <= 300.5, "{}", p.width);
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn mermaid_garbage_is_an_error() {
        assert!(diagram_png(DiagramKind::Mermaid, "flowchart LR\n A --> \n -->> ][", &DiagramOptions::default()).is_err());
    }
}
